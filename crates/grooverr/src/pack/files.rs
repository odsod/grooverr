//! The files that an explicit delete removes (ADR-0004).

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use rusqlite::Connection;

use crate::server::{
    config::Config,
    database::Db,
    error::{self, Error},
    files::FilesLock,
    problems,
    work::blocking,
};

/// Removes a song or pack from all projections and then from every library that has it (ADR-0004).
///
/// The caller holds the lock on files and keeps it until the index has changed too. Nothing is removed
/// if a library that has the folder is not writable or is `FAILED`.
///
/// # Errors
///
/// `BLOCKED_BY_PROBLEM` with `STORAGE_FAILED` if a folder cannot be used.
pub async fn remove_original(
    db: &Db,
    config: &Config,
    files: &FilesLock,
    pack_folder: &str,
    song_folder: Option<&str>,
) -> Result<(), Error> {
    let projections_dir = config.projections_dir.clone();
    let pack_folder = pack_folder.to_owned();
    let song_folder = song_folder.map(ToOwned::to_owned);
    let (libraries, projections) = db
        .read(move |conn| {
            let libraries = libraries(conn)?;
            let mut projections = conn.prepare("SELECT path FROM projection")?;
            let projections = projections.query_map([], |row| row.get::<_, String>(0))?;
            let projections = projections
                .collect::<Result<Vec<_>, _>>()?
                .into_iter()
                .filter_map(|path| {
                    path.strip_prefix("projections/")
                        .map(|name| projections_dir.join(name))
                })
                .collect::<Vec<_>>();
            Ok((libraries, projections))
        })
        .await?;
    let files = files.clone();
    blocking(move || {
        remove_original_now(
            &libraries,
            &projections,
            &pack_folder,
            song_folder.as_deref(),
            &files,
        )
    })
    .await
}

#[derive(Debug)]
struct LibraryFolder {
    folder: String,
    state: String,
    writable: bool,
}

fn libraries(conn: &Connection) -> Result<Vec<LibraryFolder>, Error> {
    let sql = "SELECT library.folder, ifnull(library_state.state, ''), ifnull(library_state.writable, 0)
        FROM library LEFT JOIN library_state ON library_state.library = library.path ORDER BY library.path";
    let mut libraries = conn.prepare(sql)?;
    let libraries = libraries.query_map([], |row| {
        Ok(LibraryFolder {
            folder: row.get(0)?,
            state: row.get(1)?,
            writable: row.get(2)?,
        })
    })?;
    Ok(libraries.collect::<Result<Vec<_>, _>>()?)
}

fn remove_original_now(
    libraries: &[LibraryFolder],
    projections: &[PathBuf],
    pack_folder: &str,
    song_folder: Option<&str>,
    files: &FilesLock,
) -> Result<(), Error> {
    // Check every folder before the first one goes.
    let mut originals = Vec::new();
    for library in libraries {
        if library.state == "FAILED" {
            return Err(blocked_folder(
                Path::new(&library.folder),
                "is not available",
            ));
        }
        let root = Path::new(&library.folder);
        let Some(pack) =
            find_pack(root, pack_folder).map_err(|cause| error::storage_failed(root, &cause))?
        else {
            continue;
        };
        let folder = match song_folder {
            Some(song_folder) => {
                let Some(song) = find_child(&pack, song_folder)
                    .map_err(|cause| error::storage_failed(&pack, &cause))?
                else {
                    continue;
                };
                song
            }
            None => pack,
        };
        if !library.writable {
            return Err(blocked_folder(root, "is not writable"));
        }
        originals.push(folder);
    }
    for projection in projections {
        let folder = match song_folder {
            Some(song_folder) => projection.join(pack_folder).join(song_folder),
            None => projection.join(pack_folder),
        };
        remove_if_there(files, &folder)?;
    }
    for folder in originals {
        remove_if_there(files, &folder)?;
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

fn blocked_folder(folder: &Path, what: &str) -> Error {
    let folder = folder.display().to_string();
    error::blocked_by_problem(problems::storage_failed(&folder, what))
}

/// A pack can be flat, or one folder down in a series folder.
fn find_pack(root: &Path, name: &str) -> io::Result<Option<PathBuf>> {
    if let Some(found) = find_child(root, name)? {
        return Ok(Some(found));
    }
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if !entry.path().is_dir() {
            continue;
        }
        match find_child(&entry.path(), name) {
            Ok(Some(found)) => return Ok(Some(found)),
            Ok(None) => {}
            Err(cause) if cause.kind() == io::ErrorKind::NotFound => {}
            Err(cause) => return Err(cause),
        }
    }
    Ok(None)
}

fn find_child(parent: &Path, name: &str) -> io::Result<Option<PathBuf>> {
    for entry in fs::read_dir(parent)? {
        let entry = entry?;
        if !entry.path().is_dir() {
            continue;
        }
        if entry
            .file_name()
            .to_str()
            .is_some_and(|found| found.eq_ignore_ascii_case(name))
        {
            return Ok(Some(entry.path()));
        }
    }
    Ok(None)
}
