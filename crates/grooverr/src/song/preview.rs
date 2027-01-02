//! The music and steps of one song, for the chart preview.

use std::path::PathBuf;

use grooverr_core::id;
use grooverr_deadsync::music::skipped_silence;
use grooverr_deadsync::preview::read_preview;
use grooverr_proto::v1::{Problem, SongPreview, Steps, problem::Reason};
use rusqlite::{Connection, OptionalExtension};

use crate::{
    app::App,
    server::{
        error::{self, Error},
        files::relative_in,
        media, problems,
        work::blocking,
    },
};

struct Found {
    path: String,
    /// That of its song folder.
    directory: PathBuf,
    simfile: String,
    music: Option<String>,
    sample_offset_seconds: Option<f64>,
    sample_length_seconds: Option<f64>,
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
    let root = &found.directory;
    let simfile = root.join(&found.simfile);
    if relative_in(root, &simfile).is_none() {
        return Err(error::not_found(&path));
    }
    let steps = read_steps(simfile).await?;
    let music = found.music.map(|music| root.join(music));
    Ok(SongPreview {
        song: id::parent(&path),
        path: Some(path),
        audio_url: music.is_some().then(|| media::url(&found.path, "audio")),
        sample_offset_seconds: found.sample_offset_seconds,
        sample_length_seconds: found.sample_length_seconds,
        skipped_silence_seconds: read_skipped_silence(music).await?,
        steps,
        ..SongPreview::default()
    })
}

pub(crate) async fn read_steps(simfile: PathBuf) -> Result<Vec<Steps>, Error> {
    let shown_file = simfile.display().to_string();
    blocking(move || {
        read_preview(&simfile).map_err(|cause| {
            error::blocked_by_problem(Problem {
                file: Some(shown_file),
                ..problems::new(Reason::INVALID_FILE, format!("{cause}."))
            })
        })
    })
    .await
}

/// Nothing if there is no music, or if it cannot be read. The steps are of use without it.
pub(crate) async fn read_skipped_silence(music: Option<PathBuf>) -> Result<Option<f64>, Error> {
    blocking(move || Ok(music.and_then(|music| skipped_silence(&music)))).await
}

fn find(conn: &Connection, path: &str) -> Result<Option<Found>, Error> {
    let sql = "SELECT song.path, song_folder.directory, simfile, music, sample_start_seconds, sample_length_seconds
        FROM song JOIN pack ON pack.id = song.pack JOIN song_folder ON song_folder.path = pack.song_folder
        WHERE song.path = ?";
    let found = conn
        .query_row(sql, [path], |row| {
            Ok(Found {
                path: row.get("path")?,
                directory: row.get::<_, String>("directory")?.into(),
                simfile: row.get("simfile")?,
                music: row.get("music")?,
                sample_offset_seconds: row.get("sample_start_seconds")?,
                sample_length_seconds: row.get("sample_length_seconds")?,
            })
        })
        .optional()?;
    Ok(found)
}
