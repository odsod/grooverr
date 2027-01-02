//! Moves what a download unpacked to its place in the song folder.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

use tokio_util::sync::CancellationToken;

use super::worker::{Halt, at};
use crate::{
    pack::originals::{is_hidden_dir, move_song_originals, plan_new_pack},
    server::{
        files::{FilesLock, child, list},
        unpack::Plan,
    },
};

/// Where a pack goes.
#[derive(Debug, Clone)]
pub(super) struct Destination {
    /// The path of the song folder.
    pub(super) song_folder: String,
    pub(super) directory: PathBuf,
    /// The path and the place of the pack in it, if the index has it already.
    pub(super) pack: Option<(String, String)>,
    /// The text of each series in a file, by its name.
    pub(super) series_texts: HashMap<String, String>,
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
    let directory = &destination.directory;
    let pack = match &destination.pack {
        Some((_, place)) => directory.join(place),
        // It can be there for less time than a refresh needs.
        None => at(child(directory, &plan.pack_folder), directory)?
            .unwrap_or_else(|| directory.join(&plan.pack_folder)),
    };
    let put = |from: &Path, to: &Path| {
        if stop.is_cancelled() {
            return Err(Halt::Stopped);
        }
        at(files.rename(from, to), to)
    };
    let new = if fs::symlink_metadata(&pack).is_err() {
        plan_new_pack(tree, &destination.series_texts)?.apply(files)?;
        put(tree, &pack)?;
        Vec::new()
    } else {
        let new = at(list(tree), tree)?.unwrap_or_default().into_iter();
        // The originals go with their song.
        let new = new.filter(|path| !is_hidden_dir(path));
        new.map(|path| (path.clone(), name_of(&path))).collect()
    };
    for (from, name) in new {
        if at(child(&pack, &name), &pack)?.is_none() {
            if from.is_dir() {
                at(
                    move_song_originals(files, tree, &pack, Path::new(&name)),
                    &pack,
                )?;
            }
            put(&from, &pack.join(name))?;
        }
    }
    let song = match plan.songs.as_slice() {
        // It can be there with other capitals.
        [song] => at(child(&pack, song), &pack)?.map(|song| name_of(&song)),
        _ => None,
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
