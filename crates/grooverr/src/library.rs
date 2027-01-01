//! `LibraryService`: the directory with all songs. The long work, to read it, is in [`refresh`].

mod misplaced;
pub mod refresh;
pub mod watch;

use std::path::Path;

use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    GetLibraryRequest, Library, LibraryService, RefreshLibraryRequest, library::State,
    problem::Reason,
};
use rusqlite::{Connection, OptionalExtension, Row};
use rustix::fs::statvfs;

use crate::{
    app::App,
    server::{caller::Caller, error::Error, row},
};

/// There is only one.
pub(crate) const PATH: &str = "library";

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl LibraryService for App {
    async fn get_library(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, GetLibraryRequest>,
    ) -> ServiceResult<Library> {
        let directory = self.config.packs_dir.clone();
        Response::ok(self.db.read(move |conn| get(conn, &directory)).await?)
    }

    async fn refresh_library(
        &self,
        ctx: RequestContext,
        _: ServiceRequest<'_, RefreshLibraryRequest>,
    ) -> ServiceResult<Library> {
        let directory = self.config.packs_dir.clone();
        let asked = self.db.write(Caller::of(&ctx), move |tx, _| {
            // Without a row, it is read for the first time soon.
            tx.execute("UPDATE library SET must_refresh = 1", [])?;
            get(tx, &directory)
        });
        let library = asked.await?;
        self.signals.refresh.wake();
        Response::ok(library)
    }
}

/// Reads how the library is.
///
/// # Errors
///
/// If the database cannot be read.
pub fn get(conn: &Connection, directory: &Path) -> Result<Library, Error> {
    let sql = "SELECT library.*, (SELECT count(*) FROM pack) AS pack_count, (SELECT count(*) FROM song) AS song_count
        FROM library";
    // Without a row, the first refresh has not started yet.
    let library = conn.query_row(sql, [], from_row).optional()?;
    Ok(Library {
        path: Some(PATH.to_owned()),
        directory: Some(directory.display().to_string()),
        free_bytes: free_bytes(directory),
        ..library.unwrap_or_else(|| Library {
            state: Some(State::CREATING.into()),
            pack_count: Some(0),
            song_count: Some(0),
            pending_song_count: Some(0),
            ..Library::default()
        })
    })
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<Library> {
    let state = row::value::<State>(row, "state")?.and_then(|state| state.as_known());
    let refresh_time = row::time(row, "refresh_time")?;
    let state = match state {
        Some(state) if !row.get::<_, bool>("must_refresh")? => state,
        _ if refresh_time.is_none() => State::CREATING,
        _ => State::UPDATING,
    };
    let mut problems = row::problems(row)?;
    if state != State::FAILED {
        // While it is read again, nobody knows if an older failure is still there.
        problems.retain(|problem| problem.reason == Some(Reason::WRONG_DIRECTORY.into()));
    }
    Ok(Library {
        state: Some(state.into()),
        problems,
        writable: row.get("writable")?,
        pack_count: row.get("pack_count")?,
        song_count: row.get("song_count")?,
        pending_song_count: row.get("pending_song_count")?,
        refresh_time: refresh_time.into(),
        ..Library::default()
    })
}

/// What Grooverr can use, and not what only the system can.
fn free_bytes(directory: &Path) -> Option<i64> {
    let disk = statvfs(directory).ok()?;
    i64::try_from(disk.f_bavail.saturating_mul(disk.f_frsize)).ok()
}

/// If the library was read at least one time. Before that, a song that is not in the index is not gone.
///
/// # Errors
///
/// If the database cannot be read.
pub fn is_read(conn: &Connection) -> Result<bool, Error> {
    let sql = "SELECT EXISTS (SELECT 1 FROM library WHERE state <> ?)";
    Ok(conn.query_row(sql, [row::name(State::CREATING)], |row| row.get(0))?)
}
