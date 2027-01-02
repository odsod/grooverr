//! `LibraryService`: the directory with all songs. The long work is in [`refresh`], to read it, and in [`measure`].

pub(crate) mod measure;
mod misplaced;
pub mod refresh;
mod space;
pub mod watch;

use std::path::Path;

use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    GetLibraryRequest, Library, LibraryService, RefreshLibraryRequest, UpdateLibraryRequest,
    library::State, problem::Reason,
};
use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    app::App,
    server::{caller::Caller, error::Error, mask, row, time},
};

/// There is only one.
pub(crate) const PATH: &str = "library";

/// The field that `UpdateLibrary` can change.
const ENABLED: &str = "sync_measurement_enabled";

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

    async fn update_library(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, UpdateLibraryRequest>,
    ) -> ServiceResult<Library> {
        let request = request.to_owned_message();
        let new = request.library.into_option().expect("required");
        let fields = mask::fields(request.update_mask.as_option(), &new);
        let directory = self.config.packs_dir.clone();
        let update = self.db.write(Caller::of(&ctx), move |tx, changes| {
            let enabled = new.sync_measurement_enabled.unwrap_or(true);
            let is_named = fields.iter().any(|field| field == ENABLED);
            if is_named && enabled != is_sync_measured(tx)? {
                tx.execute(
                    "INSERT OR REPLACE INTO library_choice (id, sync_measurement_enabled, update_time) VALUES (1, ?, ?)",
                    params![enabled, time::now()],
                )?;
                changes.update(PATH, "Library", vec![ENABLED.to_owned()]);
            }
            get(tx, &directory)
        });
        let library = update.await?;
        self.signals.measurement.wake();
        Response::ok(library)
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

/// If Grooverr measures the sync of the songs. It does until somebody turns it off.
///
/// # Errors
///
/// If the database cannot be read.
pub(crate) fn is_sync_measured(conn: &Connection) -> Result<bool, Error> {
    let sql = "SELECT sync_measurement_enabled FROM library_choice";
    let chosen = conn.query_row(sql, [], |row| row.get(0)).optional()?;
    Ok(chosen.unwrap_or(true))
}

/// Reads how the library is.
///
/// # Errors
///
/// If the database cannot be read.
pub fn get(conn: &Connection, directory: &Path) -> Result<Library, Error> {
    let sql = "SELECT library.*, (SELECT count(*) FROM pack) AS pack_count, (SELECT count(*) FROM song) AS song_count,
            -- Not known if that of one is not.
            (SELECT iif(count(*) = count(size_bytes), ifnull(sum(size_bytes), 0), NULL) FROM pack) AS size_bytes
        FROM library";
    // Without a row, the first refresh has not started yet.
    let library = conn.query_row(sql, [], from_row).optional()?;
    let sql = "SELECT update_time FROM library_choice";
    let update_time = conn.query_row(sql, [], |row| row::time(row, "update_time"));
    Ok(Library {
        path: Some(PATH.to_owned()),
        update_time: update_time.optional()?.flatten().into(),
        sync_measurement_enabled: Some(is_sync_measured(conn)?),
        directory: Some(directory.display().to_string()),
        free_bytes: space::free_bytes(directory),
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
        problems.retain(|problem| {
            let reason = problem.reason.and_then(|reason| reason.as_known());
            matches!(reason, Some(Reason::WRONG_DIRECTORY | Reason::STORAGE_LOW))
        });
    }
    Ok(Library {
        state: Some(state.into()),
        problems,
        writable: row.get("writable")?,
        pack_count: row.get("pack_count")?,
        song_count: row.get("song_count")?,
        pending_song_count: row.get("pending_song_count")?,
        refresh_time: refresh_time.into(),
        size_bytes: row.get("size_bytes")?,
        ..Library::default()
    })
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
