//! Says if a song folder is set one level too high or too low (ADR-0025). Then the library is empty or wrong without a reason.

use std::{
    fs,
    path::{Path, PathBuf},
};

use grooverr_deadsync::scan::{Scan, has_simfile, scan};
use grooverr_proto::v1::Problem;

use crate::server::problems;

/// The name of the folder with the packs in both games.
const SONGS: &str = "Songs";

/// What is probably wrong with the folder, from what a scan found in it. A wrong warning is worse than none, so it speaks only of
/// what is clear.
pub(crate) fn find(directory: &Path, scanned: &Scan) -> Option<Problem> {
    let what = if has_songs(scanned) {
        // DeadSync takes the folder as a series, so the packs show. But the game does not look beside it, where downloads go.
        let inner = only_parent(scanned).filter(|inner| is_songs_of(inner, directory))?;
        too_high(&inner)
    } else if has_simfile(directory) {
        "is too low: it is one song. Give Grooverr the folder that has the packs".to_owned()
    } else {
        let folders = folders_in(directory);
        if folders.iter().any(|folder| has_simfile(folder)) {
            too_low(directory)
        } else {
            too_high(&folders.iter().find_map(|folder| packs_in(folder))?)
        }
    };
    let name = directory.display().to_string();
    Some(problems::wrong_directory(&name, &what))
}

fn too_high(inner: &Path) -> String {
    format!(
        "is too high: the packs are in `{}`. Give Grooverr that folder",
        inner.display()
    )
}

fn too_low(directory: &Path) -> String {
    let above = directory.parent().unwrap_or(directory);
    format!(
        "is too low: the folders in it are songs, so it looks like one pack. Give Grooverr the folder above it: `{}`, or in a \
            container the one above on the host. If these are single songs, move them into a folder of their own",
        above.display()
    )
}

/// The folder with the packs, if this one has some. One with all packs in one folder is above it.
fn packs_in(folder: &Path) -> Option<PathBuf> {
    let scanned = scan(folder);
    has_songs(&scanned).then(|| only_parent(&scanned).unwrap_or_else(|| folder.to_owned()))
}

fn has_songs(scanned: &Scan) -> bool {
    scanned.packs.iter().any(|pack| !pack.songs.is_empty())
}

/// The folder that all packs are in, if it is one.
pub(super) fn only_parent(scanned: &Scan) -> Option<PathBuf> {
    let mut parents = scanned.packs.iter().map(|pack| pack.folder.parent());
    let first = parents.next()??;
    parents
        .all(|parent| parent == Some(first))
        .then(|| first.to_owned())
}

fn is_songs_of(inner: &Path, directory: &Path) -> bool {
    let is_songs = |name: &std::ffi::OsStr| name.eq_ignore_ascii_case(SONGS);
    inner.parent() == Some(directory) && inner.file_name().is_some_and(is_songs)
}

/// In the order of their names, without those that DeadSync skips, such as our own.
pub(super) fn folders_in(directory: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(directory).into_iter().flatten().flatten();
    let entries = entries.filter(|entry| !entry.file_name().to_string_lossy().starts_with("._"));
    let mut folders: Vec<_> = entries.map(|entry| entry.path()).collect();
    folders.retain(|path| path.is_dir());
    folders.sort();
    folders
}
