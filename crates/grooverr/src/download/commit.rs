use std::{
    fs, io,
    path::{Path, PathBuf},
};

use grooverr_proto::v1::download::State;

use super::unpack::{Plan, Shape};
use super::worker::{Step, failed, storage_problem};
use crate::server::{files::FilesLock, problems};

#[derive(Clone)]
pub(super) struct Existing {
    pub folder: String,
}

#[derive(Clone)]
pub(super) struct Destination {
    pub library_root: PathBuf,
    pub existing: Option<Existing>,
}

#[derive(Clone)]
pub(super) struct Committed {
    pub pack_folder: String,
    pub song_folder: Option<String>,
}

pub(super) fn tree(
    files: &FilesLock,
    plan: &Plan,
    destination: &Destination,
    wanted: &str,
    tree: &Path,
    check_stop: &mut dyn FnMut() -> bool,
) -> Result<Committed, Step> {
    if check_stop() {
        return Err(Step::Stopped);
    }
    let root = destination.library_root.as_path();
    let pack_path = resolve_pack_path(root, destination.existing.as_ref(), wanted)?;
    match plan.shape {
        Shape::Song => commit_song(files, plan, &pack_path, tree, check_stop),
        Shape::Pack => commit_pack(files, plan, &pack_path, tree, check_stop),
    }
}

fn resolve_pack_path(
    library_root: &Path,
    existing: Option<&Existing>,
    wanted: &str,
) -> Result<PathBuf, Step> {
    if let Some(existing) = existing {
        return Ok(library_root.join(&existing.folder));
    }
    find_child_ci(library_root, wanted)
        .map(|found| found.unwrap_or_else(|| library_root.join(wanted)))
        .map_err(|cause| failed(State::Importing, storage_problem(library_root, &cause)))
}

fn path_exists(path: &Path) -> Result<bool, Step> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(cause) => Err(failed(State::Importing, storage_problem(path, &cause))),
    }
}

fn io_step<T>(result: io::Result<T>, path: &Path) -> Result<T, Step> {
    result.map_err(|cause| failed(State::Importing, storage_problem(path, &cause)))
}

fn commit_song(
    files: &FilesLock,
    plan: &Plan,
    pack_path: &Path,
    tree: &Path,
    check_stop: &mut dyn FnMut() -> bool,
) -> Result<Committed, Step> {
    io_step(ensure_dir(files, pack_path), pack_path)?;
    write_singles_ini(files, pack_path);
    let song_name = plan.folder.as_str();
    let existing = io_step(find_child_ci(pack_path, song_name), pack_path)?;
    let song_folder = if let Some(path) = existing {
        name_of(&path, song_name)
    } else {
        if check_stop() {
            return Err(Step::Stopped);
        }
        let destination = pack_path.join(song_name);
        let aside = tree.with_file_name("aside");
        io_step(
            files.move_into_place(tree, &destination, &aside),
            &destination,
        )?;
        song_name.to_owned()
    };
    Ok(Committed {
        pack_folder: name_of(pack_path, plan.pack_folder()),
        song_folder: Some(song_folder),
    })
}

fn commit_pack(
    files: &FilesLock,
    plan: &Plan,
    pack_path: &Path,
    tree: &Path,
    check_stop: &mut dyn FnMut() -> bool,
) -> Result<Committed, Step> {
    let exists = path_exists(pack_path)?;
    if exists {
        match fs::metadata(pack_path) {
            Ok(metadata) if metadata.is_dir() => {}
            Ok(_) => {
                return Err(failed(
                    State::Importing,
                    problems::storage_failed(&pack_path.display().to_string(), "is not a folder"),
                ));
            }
            Err(cause) => return Err(failed(State::Importing, storage_problem(pack_path, &cause))),
        }
        let mut children = match fs::read_dir(tree) {
            Ok(entries) => entries
                .filter_map(Result::ok)
                .map(|entry| entry.file_name())
                .collect::<Vec<_>>(),
            Err(cause) => return Err(failed(State::Importing, storage_problem(tree, &cause))),
        };
        children.sort();
        for child in children {
            let child_name = child.to_string_lossy().into_owned();
            match find_child_ci(pack_path, &child_name) {
                Ok(Some(_)) => continue,
                Ok(None) => {}
                Err(cause) => {
                    return Err(failed(State::Importing, storage_problem(pack_path, &cause)));
                }
            }
            if check_stop() {
                return Err(Step::Stopped);
            }
            let destination = pack_path.join(&child);
            io_step(files.rename(&tree.join(&child), &destination), &destination)?;
        }
    } else {
        if let Some(parent) = pack_path.parent() {
            io_step(ensure_dir(files, parent), parent)?;
        }
        if check_stop() {
            return Err(Step::Stopped);
        }
        let aside = tree.with_file_name("aside");
        io_step(files.move_into_place(tree, pack_path, &aside), pack_path)?;
    }
    let song_folder = match plan.single_song.as_deref() {
        Some(song) => Some(match find_child_ci(pack_path, song) {
            Ok(Some(path)) => name_of(&path, song),
            Ok(None) => song.to_owned(),
            Err(cause) => {
                return Err(failed(State::Importing, storage_problem(pack_path, &cause)));
            }
        }),
        None => None,
    };
    Ok(Committed {
        pack_folder: name_of(pack_path, plan.pack_folder()),
        song_folder,
    })
}

fn name_of(path: &Path, fallback: &str) -> String {
    path.file_name().map_or_else(
        || fallback.to_owned(),
        |name| name.to_string_lossy().into_owned(),
    )
}

fn ensure_dir(files: &FilesLock, path: &Path) -> io::Result<()> {
    match fs::metadata(path) {
        Ok(metadata) if metadata.is_dir() => Ok(()),
        Ok(_) => Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "there is a file with this name",
        )),
        Err(error) if error.kind() == io::ErrorKind::NotFound => files.create_dir(path),
        Err(error) => Err(error),
    }
}

fn find_child_ci(parent: &Path, name: &str) -> io::Result<Option<PathBuf>> {
    let entries = match fs::read_dir(parent) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    for entry in entries {
        let entry = entry?;
        if entry
            .file_name()
            .to_string_lossy()
            .eq_ignore_ascii_case(name)
        {
            return Ok(Some(entry.path()));
        }
    }
    Ok(None)
}

fn write_singles_ini(files: &FilesLock, pack_path: &Path) {
    let written = match find_child_ci(pack_path, "Pack.ini") {
        Ok(Some(_)) => Ok(()),
        Ok(None) => files.replace(&pack_path.join("Pack.ini"), SINGLES_PACK_INI.as_bytes()),
        Err(error) => Err(error),
    };
    if let Err(error) = written {
        tracing::warn!(path = %pack_path.display(), %error, "cannot write Pack.ini");
    }
}

const SINGLES_PACK_INI: &str = "[Group]\n# Written by DeadSync's Find Content.\n\
# Songs downloaded one at a time land here, all null-synced: one from\n\
# an ITG-synced pack has its offsets moved 9 ms as it installs.\n\
Version=1\nSyncOffset=NULL\n";
