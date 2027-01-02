//! `LibraryService`: the directory with all songs. The long work is in [`refresh`], to read it, and in [`measure`].

pub(crate) mod measure;
mod misplaced;
pub mod refresh;
mod space;
pub(crate) mod videos;
pub mod watch;

use std::path::Path;

use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    GetLibraryRequest, Library, LibraryService, PurgeLibraryVideosRequest, RefreshLibraryRequest,
    UpdateLibraryRequest, library::State, problem::Reason,
};
use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    app::App,
    server::{caller::Caller, error::Error, mask, row, time},
};

/// There is only one.
pub(crate) const PATH: &str = "library";

/// The fields that `UpdateLibrary` can change.
const SYNC_MEASUREMENT_ENABLED: &str = "sync_measurement_enabled";
const VIDEOS_KEPT: &str = "videos_kept";
/// Those that `PurgeLibraryVideos` changes.
const DELETABLE_VIDEO_COUNT: &str = "deletable_video_count";
const DELETABLE_VIDEO_BYTES: &str = "deletable_video_bytes";

/// What somebody chose for the library.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Choice {
    /// Grooverr measures the sync of the songs.
    pub(crate) sync_measurement_enabled: bool,
    /// New downloads keep the videos behind their songs.
    pub(crate) videos_kept: bool,
}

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
            let old = choice(tx)?;
            let mut chosen = old;
            for field in &fields {
                match field.as_str() {
                    SYNC_MEASUREMENT_ENABLED => {
                        chosen.sync_measurement_enabled =
                            new.sync_measurement_enabled.unwrap_or(true);
                    }
                    VIDEOS_KEPT => chosen.videos_kept = new.videos_kept.unwrap_or(true),
                    _ => {}
                }
            }
            if chosen != old {
                tx.execute(
                    "INSERT OR REPLACE INTO library_choice (id, sync_measurement_enabled, videos_kept, update_time)
                        VALUES (1, ?, ?, ?)",
                    params![chosen.sync_measurement_enabled, chosen.videos_kept, time::now()],
                )?;
                let changed = [
                    (SYNC_MEASUREMENT_ENABLED, chosen.sync_measurement_enabled != old.sync_measurement_enabled),
                    (VIDEOS_KEPT, chosen.videos_kept != old.videos_kept),
                ];
                let changed = changed.into_iter().filter(|(_, is_changed)| *is_changed);
                let changed = changed.map(|(field, _)| field.to_owned()).collect();
                changes.update(PATH, "Library", changed);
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

    async fn purge_library_videos(
        &self,
        ctx: RequestContext,
        _: ServiceRequest<'_, PurgeLibraryVideosRequest>,
    ) -> ServiceResult<Library> {
        videos::purge(self, Caller::of(&ctx)).await?;
        let directory = self.config.packs_dir.clone();
        Response::ok(self.db.read(move |conn| get(conn, &directory)).await?)
    }
}

/// What somebody chose. Until then, all is on.
///
/// # Errors
///
/// If the database cannot be read.
pub(crate) fn choice(conn: &Connection) -> Result<Choice, Error> {
    let sql = "SELECT sync_measurement_enabled, videos_kept FROM library_choice";
    let chosen = conn.query_row(sql, [], |row| {
        Ok(Choice {
            sync_measurement_enabled: row.get("sync_measurement_enabled")?,
            videos_kept: row.get("videos_kept")?,
        })
    });
    Ok(chosen.optional()?.unwrap_or(Choice {
        sync_measurement_enabled: true,
        videos_kept: true,
    }))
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
    let Choice {
        sync_measurement_enabled,
        videos_kept,
    } = choice(conn)?;
    let sql = "SELECT ifnull(sum(json_array_length(videos)), 0), ifnull(sum(video_bytes), 0) FROM song WHERE videos <> '[]'";
    let (video_count, video_bytes) =
        conn.query_row(sql, [], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(Library {
        path: Some(PATH.to_owned()),
        update_time: update_time.optional()?.flatten().into(),
        sync_measurement_enabled: Some(sync_measurement_enabled),
        videos_kept: Some(videos_kept),
        deletable_video_count: Some(video_count),
        deletable_video_bytes: Some(video_bytes),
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
