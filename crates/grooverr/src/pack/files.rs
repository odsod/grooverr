//! The files that an explicit delete removes (ADR-0004).

use std::{io, path::Path};

use grooverr_deadsync::scan::scan;
use grooverr_proto::v1::library::State;
use rusqlite::Connection;

use super::originals;
use crate::{
    app::App,
    server::{
        error::{self, Error},
        files::{self, FilesLock},
        problems, row,
        work::blocking,
    },
};

/// Removes a song or pack from the library (ADR-0004).
///
/// The caller holds the lock on files and keeps it until the index has changed too. Nothing is removed if the library is not
/// writable or is `FAILED`.
///
/// # Errors
///
/// `BLOCKED_BY_PROBLEM` with `STORAGE_FAILED` if a directory cannot be used.
pub async fn delete_files(
    app: &App,
    files: &FilesLock,
    pack_folder: &str,
    song_folder: Option<&str>,
) -> Result<(), Error> {
    let root = app.config.packs_dir.clone();
    // Its files can be on a disk that is not there now, and then the song would come back.
    if app.db.read(library_has_failed).await? {
        return Err(blocked(&root, "is not available"));
    }
    let pack_folder = pack_folder.to_owned();
    let song_folder = song_folder.map(ToOwned::to_owned);
    let files = files.clone();
    blocking(move || delete_files_now(&root, &pack_folder, song_folder.as_deref(), &files)).await
}

fn library_has_failed(conn: &Connection) -> Result<bool, Error> {
    let sql = "SELECT EXISTS (SELECT 1 FROM library WHERE state = ?)";
    Ok(conn.query_row(sql, [row::name(State::FAILED)], |row| row.get(0))?)
}

fn blocked(folder: &Path, what: &str) -> Error {
    error::blocked_by_problem(problems::storage_failed(
        &folder.display().to_string(),
        what,
    ))
}

fn delete_files_now(
    root: &Path,
    pack_folder: &str,
    song_folder: Option<&str>,
    files: &FilesLock,
) -> Result<(), Error> {
    files::check_writable(root).map_err(error::blocked_by_problem)?;
    let scanned = scan(root);
    let is_pack = |name: &str| name.eq_ignore_ascii_case(pack_folder);
    let refused = scanned.refused.iter().find(|refused| {
        let name = refused.folder.file_name().and_then(|name| name.to_str());
        refused.folder == root || name.is_some_and(is_pack)
    });
    if let Some(refused) = refused {
        let what = format!("is not used by DeadSync: {}", refused.reason);
        return Err(blocked(&refused.folder, &what));
    }
    let mut packs = scanned.packs.iter();
    let Some(pack) = packs.find(|pack| pack.pack.folder_name.as_deref().is_some_and(is_pack))
    else {
        return Ok(());
    };
    let Some(song_folder) = song_folder else {
        return remove_if_there(files, &pack.folder);
    };
    let mut songs = pack.songs.iter();
    let Some(song) = songs.find(|song| song.name().eq_ignore_ascii_case(song_folder)) else {
        return Ok(());
    };
    remove_if_there(files, &song.folder)?;
    let pack_dir = song.folder.parent().unwrap_or(&pack.folder);
    originals::remove_song_originals(files, pack_dir, Path::new(&song.name()))
        .map_err(|error| error::storage_failed(&song.folder, &error))
}

fn remove_if_there(files: &FilesLock, folder: &Path) -> Result<(), Error> {
    match files.remove_tree(folder) {
        Ok(()) => Ok(()),
        Err(cause) if cause.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(cause) => Err(error::storage_failed(folder, &cause)),
    }
}
