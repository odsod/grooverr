//! `LibraryService`: all songs of all song folders. The long work is in [`refresh`], to read a song folder, and in [`measure`].

pub(crate) mod measure;
pub mod refresh;
pub(crate) mod videos;
pub mod watch;

use std::path::PathBuf;

use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    GetLibraryRequest, Library, LibraryService, PurgeLibraryVideosRequest, UpdateLibraryRequest,
    song_folder::State,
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
        let data_dirs = self.config.data_dirs.clone();
        Response::ok(self.db.read(move |conn| get(conn, &data_dirs)).await?)
    }

    async fn update_library(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, UpdateLibraryRequest>,
    ) -> ServiceResult<Library> {
        let request = request.to_owned_message();
        let new = request.library.into_option().expect("required");
        let fields = mask::fields(request.update_mask.as_option(), &new);
        let data_dirs = self.config.data_dirs.clone();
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
            get(tx, &data_dirs)
        });
        let library = update.await?;
        self.signals.measurement.wake();
        Response::ok(library)
    }

    async fn purge_library_videos(
        &self,
        ctx: RequestContext,
        _: ServiceRequest<'_, PurgeLibraryVideosRequest>,
    ) -> ServiceResult<Library> {
        videos::purge(self, Caller::of(&ctx)).await?;
        let data_dirs = self.config.data_dirs.clone();
        Response::ok(self.db.read(move |conn| get(conn, &data_dirs)).await?)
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

/// Reads how much is in the library.
///
/// # Errors
///
/// If the database cannot be read.
pub fn get(conn: &Connection, data_dirs: &[PathBuf]) -> Result<Library, Error> {
    let sql = "SELECT (SELECT count(*) FROM pack) AS pack_count, (SELECT count(*) FROM song) AS song_count,
            -- Not known if that of one is not.
            (SELECT iif(count(*) = count(size_bytes), ifnull(sum(size_bytes), 0), NULL) FROM pack) AS size_bytes,
            (SELECT update_time FROM library_choice) AS update_time";
    let library = conn.query_row(sql, [], from_row)?;
    let data_dirs = data_dirs.iter().map(|data| data.display().to_string());
    let Choice {
        sync_measurement_enabled,
        videos_kept,
    } = choice(conn)?;
    let (video_count, video_bytes) = videos::count(conn)?;
    Ok(Library {
        data_directories: data_dirs.collect(),
        sync_measurement_enabled: Some(sync_measurement_enabled),
        videos_kept: Some(videos_kept),
        deletable_video_count: Some(video_count),
        deletable_video_bytes: Some(video_bytes),
        ..library
    })
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<Library> {
    Ok(Library {
        path: Some(PATH.to_owned()),
        update_time: row::time(row, "update_time")?.into(),
        pack_count: row.get("pack_count")?,
        song_count: row.get("song_count")?,
        size_bytes: row.get("size_bytes")?,
        ..Library::default()
    })
}

/// If each song folder was read at least one time. Before that, a song that is not in the index is not gone.
///
/// # Errors
///
/// If the database cannot be read.
pub fn is_read(conn: &Connection) -> Result<bool, Error> {
    let sql = "SELECT NOT EXISTS (SELECT 1 FROM song_folder
        LEFT JOIN song_folder_state state ON state.song_folder = song_folder.path
        WHERE ifnull(state.state, ?1) = ?1)";
    Ok(conn.query_row(sql, [row::name(State::INITIALIZING)], |row| row.get(0))?)
}
