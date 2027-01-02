//! Looks for directories with packs in what Grooverr can see (ADR-0055). It only proposes.

use std::path::{Path, PathBuf};

use grooverr_deadsync::scan::{has_simfile, scan};
use grooverr_proto::v1::{DetectSongFoldersResponse, SongFolder};

use super::{misplaced, name_of, space, text};
use crate::server::{
    config::Config,
    directory::{LEVELS, MOST, folders_in, search},
    files::{NotWritable, check_writable},
};

/// How many folders it looks in to know if a directory has packs. Without a container, the data of all programs of the user is there.
const MOST_LOOKS: usize = 200;
/// Looks in each of the data directories, and two levels down.
pub(super) fn detect(config: &Config, added: &[SongFolder]) -> DetectSongFoldersResponse {
    let added = added.iter().filter_map(|folder| folder.directory.as_ref());
    let search = search(config, added.map(PathBuf::from), packs_in);
    let found = search.found.iter();
    let mut song_folders = found
        .map(|(directory, pack_count)| propose(&config.data_dirs, directory, *pack_count))
        .collect::<Vec<_>>();
    song_folders.sort_by_key(|folder| std::cmp::Reverse(folder.pack_count));
    song_folders.truncate(MOST);
    DetectSongFoldersResponse {
        problems: search.problems,
        song_folders,
        other_directories: search.other_directories,
        ..DetectSongFoldersResponse::default()
    }
}

/// Where the packs of a directory are, and how many.
fn packs_in(directory: &Path, level: usize, is_above: bool) -> Option<(PathBuf, usize)> {
    // The folder above all can have a game and a disk, which look like two series with packs.
    let deepest = if level == 0 { 2 } else { 3 };
    let mut looks = MOST_LOOKS;
    if is_above || !has_packs(directory, deepest, &mut looks) {
        return None;
    }
    let scanned = scan(directory);
    let packs = scanned.packs.iter().filter(|pack| !pack.songs.is_empty());
    // If all are in one folder, that is the one, such as `songs` of a game.
    let inner = misplaced::only_parent(&scanned).filter(|_| level < LEVELS);
    Some((inner.unwrap_or_else(|| directory.to_owned()), packs.count()))
}

fn propose(data_dirs: &[PathBuf], directory: &Path, pack_count: usize) -> SongFolder {
    let writable = check_writable(directory);
    SongFolder {
        display_name: Some(name_of(data_dirs, directory)),
        directory: Some(text(directory)),
        writable: Some(writable.is_ok()),
        free_bytes: space::free_bytes(directory),
        pack_count: i32::try_from(pack_count).ok(),
        problems: writable
            .err()
            .and_then(NotWritable::fault)
            .into_iter()
            .collect(),
        ..SongFolder::default()
    }
}

/// If there is a song so many levels down, or one less. It reads only the names of files, and stops after some folders.
fn has_packs(directory: &Path, deepest: usize, looks: &mut usize) -> bool {
    folders_in(directory).iter().any(|folder| {
        if *looks == 0 {
            return false;
        }
        *looks -= 1;
        // A simfile directly here is that of one song, and no pack.
        if deepest == 1 {
            return has_simfile(folder);
        }
        if has_simfile(folder) {
            return false;
        }
        has_packs(folder, deepest - 1, looks) || (deepest == 3 && has_packs(folder, 1, looks))
    })
}
