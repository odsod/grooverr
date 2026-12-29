//! The files that an explicit delete removes (ADR-0004).

use std::{
    io,
    path::{Path, PathBuf},
};

use grooverr_deadsync::scan::scan;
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
    let (wanted_pack, wanted_song) = (pack_folder.clone(), song_folder.clone());
    let (libraries, projections, songs) = db
        .read(move |conn| {
            let libraries = libraries(conn)?;
            let mut query = conn.prepare("SELECT path FROM projection")?;
            let projections = query.query_map([], |row| row.get::<_, String>(0))?;
            let projections = projections
                .collect::<Result<Vec<_>, _>>()?
                .into_iter()
                .filter_map(|path| {
                    path.strip_prefix("projections/")
                        .map(|name| projections_dir.join(name))
                })
                .collect::<Vec<_>>();
            let songs = if let Some(song) = &wanted_song {
                vec![song.clone()]
            } else {
                let mut songs = conn
                    .prepare("SELECT folder_name FROM song WHERE pack_folder = ? ORDER BY path")?;
                let songs = songs.query_map([&wanted_pack], |row| row.get::<_, String>(0))?;
                songs.collect::<Result<Vec<_>, _>>()?
            };
            Ok((libraries, projections, songs))
        })
        .await?;
    let files = files.clone();
    blocking(move || {
        remove_original_now(
            &libraries,
            &projections,
            &pack_folder,
            song_folder.as_deref(),
            &songs,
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
    songs: &[String],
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
        let root = PathBuf::from(&library.folder);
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
        let folder = match song_folder {
            Some(song_folder) => {
                let Some(song) = pack
                    .songs
                    .iter()
                    .find(|song| song.name().eq_ignore_ascii_case(song_folder))
                else {
                    continue;
                };
                song.folder.clone()
            }
            None => pack.folder.clone(),
        };
        if !library.writable {
            return Err(blocked_folder(&root, "is not writable"));
        }
        originals.push(folder);
    }
    // Projections go first, then the originals (ADR-0004).
    for projection in projections {
        for song in songs {
            remove_if_there(files, &projection.join(pack_folder).join(song))?;
        }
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
