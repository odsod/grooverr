//! Moves what a download unpacked to its place in a library.

use std::{
    fs,
    path::{Path, PathBuf},
};

use tokio_util::sync::CancellationToken;

use super::{
    unpack::{Plan, Shape},
    worker::{Halt, at},
};
use crate::server::files::{FilesLock, child, list};

/// Where a pack goes.
pub(super) struct Destination {
    /// The folder of the library.
    pub(super) library: PathBuf,
    /// The folder of the pack in it, if the index has it already.
    pub(super) pack: Option<String>,
}

/// The folders where the songs are now.
#[derive(Clone)]
pub(super) struct Committed {
    pub(super) pack: String,
    /// Only if it is a single song.
    pub(super) song: Option<String>,
}

/// A new pack comes as a whole. If it is there already, only what it does not have comes, one song after the other.
pub(super) fn commit(
    files: &FilesLock,
    plan: &Plan,
    destination: &Destination,
    tree: &Path,
    stop: &CancellationToken,
) -> Result<Committed, Halt> {
    let library = &destination.library;
    let pack = match &destination.pack {
        Some(folder) => library.join(folder),
        // It can be there for less time than a refresh needs.
        None => at(child(library, plan.pack_folder()), library)?
            .unwrap_or_else(|| library.join(plan.pack_folder())),
    };
    let put = |from: &Path, to: &Path| {
        if stop.is_cancelled() {
            return Err(Halt::Stopped);
        }
        at(files.rename(from, to), to)
    };
    let new = match plan.shape {
        Shape::Song => {
            at(files.create_dir(&pack), &pack)?;
            vec![(tree.to_owned(), plan.folder.clone())]
        }
        Shape::Pack if fs::symlink_metadata(&pack).is_err() => {
            put(tree, &pack)?;
            Vec::new()
        }
        Shape::Pack => {
            let new = at(list(tree), tree)?.unwrap_or_default().into_iter();
            new.map(|path| (path.clone(), name_of(&path))).collect()
        }
    };
    for (from, name) in new {
        if at(child(&pack, &name), &pack)?.is_none() {
            put(&from, &pack.join(name))?;
        }
    }
    let song = match &plan.single_song {
        // It can be there with other capitals.
        Some(song) => at(child(&pack, song), &pack)?.map(|song| name_of(&song)),
        None => None,
    };
    Ok(Committed {
        pack: name_of(&pack),
        song,
    })
}

fn name_of(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}
