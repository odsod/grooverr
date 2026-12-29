//! The music and steps of one song, for the chart preview.

use std::path::PathBuf;

use grooverr_core::sync;
use grooverr_deadsync::preview::read_preview;
use grooverr_proto::v1::{Problem, SongPreview, Steps, Sync, problem::Reason};
use rusqlite::{Connection, OptionalExtension};

use crate::{
    app::App,
    server::{
        error::{self, Error},
        files::relative_in,
        media, problems, row,
        work::blocking,
    },
};

struct Found {
    path: String,
    simfile: String,
    library_folder: String,
    has_music: bool,
    sample_offset_seconds: Option<f64>,
    sample_length_seconds: Option<f64>,
    sync: Option<Sync>,
}

/// Reads one song's preview.
///
/// # Errors
///
/// `NOT_FOUND`, or `BLOCKED_BY_PROBLEM` if its simfile cannot be read.
pub async fn get(app: &App, path: String) -> Result<SongPreview, Error> {
    let song_path = path
        .strip_suffix("/preview")
        .ok_or_else(|| error::not_found(&path))?
        .to_owned();
    let found = {
        let song_path = song_path.clone();
        app.db.read(move |conn| find(conn, &song_path)).await?
    };
    let Some(found) = found else {
        return Err(error::not_found(&path));
    };
    let delta = delta(found.sync);
    let root = PathBuf::from(&found.library_folder);
    let simfile = root.join(&found.simfile);
    if relative_in(&root, &simfile).is_none() {
        return Err(error::not_found(&path));
    }
    let steps = read_steps(simfile, delta).await?;
    Ok(SongPreview {
        path: Some(path),
        audio_url: found.has_music.then(|| media::url(&found.path, "audio")),
        sample_offset_seconds: found.sample_offset_seconds,
        sample_length_seconds: found.sample_length_seconds,
        steps,
        ..SongPreview::default()
    })
}

pub(crate) fn delta(sync: Option<Sync>) -> f32 {
    sync.and_then(|sync| sync::correction_delta(sync, Sync::NULL_SYNC))
        .unwrap_or(0.0)
}

pub(crate) async fn read_steps(simfile: PathBuf, delta: f32) -> Result<Vec<Steps>, Error> {
    let shown_file = simfile.display().to_string();
    blocking(move || {
        read_preview(&simfile, delta).map_err(|cause| {
            error::blocked_by_problem(Problem {
                file: Some(shown_file),
                ..problems::new(Reason::INVALID_FILE, format!("{cause}."))
            })
        })
    })
    .await
}

fn find(conn: &Connection, path: &str) -> Result<Option<Found>, Error> {
    let sql = "SELECT song.path, song.simfile, song.music IS NOT NULL AS has_music,
            song.sample_start_seconds, song.sample_length_seconds, song.sync, library.folder AS library_folder
        FROM song JOIN library ON library.path = song.library WHERE song.path = ?";
    let found = conn
        .query_row(sql, [path], |row| {
            Ok(Found {
                path: row.get("path")?,
                simfile: row.get("simfile")?,
                library_folder: row.get("library_folder")?,
                has_music: row.get("has_music")?,
                sample_offset_seconds: row.get("sample_start_seconds")?,
                sample_length_seconds: row.get("sample_length_seconds")?,
                sync: row::value::<Sync>(row, "sync")?.and_then(|value| value.as_known()),
            })
        })
        .optional()?;
    Ok(found)
}
