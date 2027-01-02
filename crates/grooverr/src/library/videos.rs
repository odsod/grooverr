//! Deletes the videos behind songs, to save space (ADR-0056). Which ones those are, `grooverr-deadsync` says.

use std::{fs, io, path::PathBuf, sync::Mutex};

use grooverr_deadsync::{scan::song_simfile, song::read_all};
use rusqlite::Connection;

use super::{DELETABLE_VIDEO_BYTES, DELETABLE_VIDEO_COUNT, PATH};
use crate::{
    app::App,
    server::{
        caller::Caller,
        database::Changes,
        error::{self, Error},
        files::FilesLock,
        time,
        work::blocking,
    },
};

/// The songs with videos that can go. In a song folder that is read-only, none can.
const FROM: &str = "FROM song JOIN pack ON pack.id = song.pack JOIN song_folder ON song_folder.path = pack.song_folder
    JOIN song_folder_state state ON state.song_folder = song_folder.path WHERE song.videos <> '[]' AND state.writable";

/// A song of the index with videos that can go.
struct WithVideos {
    id: i64,
    /// The directory of its song folder.
    directory: PathBuf,
    place: String,
    simfile: String,
    simfile_time: String,
    /// The names of the files.
    videos: Vec<String>,
}

/// How many videos can go, and how many bytes they have.
///
/// # Errors
///
/// If the database cannot be read.
pub(super) fn count(conn: &Connection) -> Result<(i32, i64), Error> {
    let sql = format!(
        "SELECT ifnull(sum(json_array_length(song.videos)), 0), ifnull(sum(song.video_bytes), 0) {FROM}"
    );
    Ok(conn.query_row(&sql, [], |row| Ok((row.get(0)?, row.get(1)?)))?)
}

/// Deletes the videos of the library that the index counts. What cannot be deleted stays in the count.
///
/// # Errors
///
/// If none could be deleted, with the reason of the first one.
pub(super) async fn purge(app: &App, caller: &Caller) -> Result<(), Error> {
    // A refresh that runs could bring a video back into the index.
    let _no_refresh = app.refreshing.lock().await;
    let files = app.files.lock().await;
    let songs = app.db.read(with_videos).await?;
    if songs.is_empty() {
        return Ok(());
    }
    let (done, failure) = blocking(move || {
        let mut done = Vec::new();
        let mut failure = None;
        for song in songs {
            match delete(&files, &song) {
                Ok(true) => done.push(song.id),
                Ok(false) => {}
                Err(error) => {
                    let folder = song.directory.join(&song.place);
                    tracing::warn!(folder = %folder.display(), %error, "cannot delete a video");
                    failure.get_or_insert(error::storage_failed(&folder, &error));
                }
            }
        }
        Ok((done, failure))
    })
    .await?;
    let has_deleted = !done.is_empty();
    let save = move |tx: &rusqlite::Transaction<'_>, changes: &mut Changes| {
        let mut pack = tx.prepare(
            "UPDATE pack SET size_bytes = size_bytes - song.video_bytes FROM song WHERE song.id = ? AND pack.id = song.pack",
        )?;
        let mut song = tx.prepare("UPDATE song SET videos = '[]', video_bytes = 0 WHERE id = ?")?;
        for id in &done {
            pack.execute([id])?;
            song.execute([id])?;
        }
        if !done.is_empty() {
            let fields = [DELETABLE_VIDEO_COUNT, DELETABLE_VIDEO_BYTES];
            changes.update(PATH, "Library", fields.map(ToOwned::to_owned).to_vec());
        }
        Ok(())
    };
    app.db.write(caller, save).await?;
    // The folders have changed, also those where only a part could be deleted.
    app.signals.refresh.wake();
    match failure {
        Some(failure) if !has_deleted => Err(failure),
        _ => Ok(()),
    }
}

fn with_videos(conn: &Connection) -> Result<Vec<WithVideos>, Error> {
    let sql = format!(
        "SELECT song.id, song_folder.directory, song.place, song.simfile, song.simfile_time, song.videos {FROM} ORDER BY song.id"
    );
    let mut songs = conn.prepare(&sql)?;
    let songs = songs.query_map([], |row| {
        let videos = row.get::<_, String>("videos")?;
        Ok(WithVideos {
            id: row.get("id")?,
            directory: row.get::<_, String>("directory")?.into(),
            place: row.get("place")?,
            simfile: row.get("simfile")?,
            simfile_time: row.get("simfile_time")?,
            videos: serde_json::from_str(&videos).unwrap_or_default(),
        })
    })?;
    Ok(songs.collect::<Result<_, _>>()?)
}

/// Says if they are gone. If the simfile has changed since the song was read, it can need them now, so they stay until the next time.
fn delete(files: &FilesLock, song: &WithVideos) -> io::Result<bool> {
    let simfile = fs::metadata(song.directory.join(&song.simfile))?;
    if time::of_file(&simfile) != song.simfile_time {
        return Ok(false);
    }
    for video in &song.videos {
        files.delete(&song.directory.join(&song.place).join(video))?;
    }
    Ok(true)
}

/// Deletes the videos of songs that are not in the library yet.
///
/// # Errors
///
/// If one cannot be deleted.
pub(crate) fn delete_new(files: &FilesLock, folders: &[PathBuf]) -> io::Result<()> {
    let simfiles = folders.iter().filter_map(|folder| song_simfile(folder));
    let simfiles = simfiles.collect::<Vec<_>>();
    let simfiles = simfiles.iter().map(PathBuf::as_path).collect::<Vec<_>>();
    let videos = Mutex::new(Vec::new());
    read_all(&simfiles, |_, read| {
        // A song that cannot be read keeps its files.
        let found = read.map_or_default(|read| read.media.videos);
        videos.lock().expect("reading songs").extend(found);
        true
    });
    for video in videos.into_inner().expect("reading songs") {
        files.delete(&video.file)?;
    }
    Ok(())
}
