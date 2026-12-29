//! The files that an explicit delete removes (ADR-0004).

use std::{
    io,
    path::{Path, PathBuf},
};

use grooverr_deadsync::scan::scan;
use rusqlite::Connection;

use super::originals::{self, Folder, blocked_folder};
use crate::server::{
    database::Db,
    error::{self, Error},
    files::FilesLock,
    work::blocking,
};

/// Removes a song or pack from every folder that has it (ADR-0004).
///
/// The caller holds the lock on files and keeps it until the index has changed too. Nothing is removed
/// if a folder that has the pack is not writable or is `FAILED`.
///
/// # Errors
///
/// `BLOCKED_BY_PROBLEM` with `STORAGE_FAILED` if a directory cannot be used.
pub async fn delete_files(
    db: &Db,
    files: &FilesLock,
    pack_folder: &str,
    song_folder: Option<&str>,
) -> Result<(), Error> {
    let pack_folder = pack_folder.to_owned();
    let song_folder = song_folder.map(ToOwned::to_owned);
    let folders = db.read(folder_statuses).await?;
    let files = files.clone();
    blocking(move || delete_files_now(&folders, &pack_folder, song_folder.as_deref(), &files)).await
}

fn folder_statuses(conn: &Connection) -> Result<Vec<Folder>, Error> {
    let sql = "SELECT folder.directory, ifnull(folder_state.state, ''), ifnull(folder_state.writable, 0)
        FROM folder LEFT JOIN folder_state ON folder_state.folder = folder.path ORDER BY folder.path";
    let mut folders = conn.prepare(sql)?;
    let folders = folders.query_map([], |row| {
        Ok(Folder {
            directory: row.get(0)?,
            state: row.get(1)?,
            writable: row.get(2)?,
        })
    })?;
    Ok(folders.collect::<Result<Vec<_>, _>>()?)
}

struct Delete {
    folder: PathBuf,
    originals: Option<(PathBuf, PathBuf)>,
}

fn delete_files_now(
    folders: &[Folder],
    pack_folder: &str,
    song_folder: Option<&str>,
    files: &FilesLock,
) -> Result<(), Error> {
    // Check every folder before the first one goes.
    let mut deletes = Vec::new();
    for folder in folders {
        if folder.state == "FAILED" {
            return Err(blocked_folder(
                Path::new(&folder.directory),
                "is not available",
            ));
        }
        let root = PathBuf::from(&folder.directory);
        let scanned = scan(std::slice::from_ref(&root));
        if let Some(refused) = scanned.refused.iter().find(|refused| {
            refused.folder == root
                || refused
                    .folder
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.eq_ignore_ascii_case(pack_folder))
        }) {
            let what = format!("is not used by DeadSync: {}", refused.reason);
            return Err(blocked_folder(&refused.folder, &what));
        }
        let Some(pack) = scanned.packs.iter().find(|pack| {
            pack.pack
                .folder_name
                .as_deref()
                .is_some_and(|name| name.eq_ignore_ascii_case(pack_folder))
        }) else {
            continue;
        };
        let (place, originals) = match song_folder {
            Some(song_folder) => {
                let Some(song) = pack
                    .songs
                    .iter()
                    .find(|song| song.name().eq_ignore_ascii_case(song_folder))
                else {
                    continue;
                };
                let relative = song
                    .folder
                    .strip_prefix(&pack.folder)
                    .map_err(|error| error::internal(&error))?
                    .to_path_buf();
                (song.folder.clone(), Some((pack.folder.clone(), relative)))
            }
            None => (pack.folder.clone(), None),
        };
        if !folder.writable {
            return Err(blocked_folder(&root, "is not writable"));
        }
        deletes.push(Delete {
            folder: place,
            originals,
        });
    }
    for delete in deletes {
        remove_if_there(files, &delete.folder)?;
        if let Some((pack_dir, relative_dir)) = delete.originals {
            originals::remove_song_originals(files, &pack_dir, &relative_dir)
                .map_err(|error| error::storage_failed(&delete.folder, &error))?;
        }
    }
    Ok(())
}

fn remove_if_there(files: &FilesLock, folder: &Path) -> Result<(), Error> {
    match files.remove_tree(folder) {
        Ok(()) => Ok(()),
        Err(cause) if cause.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(cause) => Err(error::storage_failed(folder, &cause)),
    }
}
