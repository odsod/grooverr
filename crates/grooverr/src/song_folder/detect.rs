//! Looks for directories with packs in what Grooverr can see (ADR-0055). It only proposes.

use std::{
    fs,
    path::{Path, PathBuf},
};

use grooverr_deadsync::scan::{has_simfile, scan};
use grooverr_proto::v1::{DetectSongFoldersResponse, Problem, SongFolder};

use super::{misplaced, name_of, space, text};
use crate::server::{
    config::{Config, GAMES_IN_HOME},
    directory::overlap,
    files::{NotWritable, check_writable},
    problems,
};

/// How many levels below a data directory it looks.
const LEVELS: usize = 2;
/// How many folders it looks in to know if a directory has packs. Without a container, the data of all programs of the user is there.
const MOST_LOOKS: usize = 200;
/// The most that the answer can have.
const MOST: usize = 100;

/// Looks in each of the data directories, and two levels down.
pub(super) fn detect(config: &Config, added: &[SongFolder]) -> DetectSongFoldersResponse {
    let added = added.iter().filter_map(|folder| folder.directory.as_ref());
    let mut search = Search {
        skipped: added.map(|directory| real(Path::new(directory))).collect(),
        found: Vec::new(),
    };
    search.skipped.push(real(&config.config_dir));
    let mut problems = Vec::new();
    let mut others = Vec::new();
    for data in &config.data_dirs {
        problems.extend(problem_of(data));
        search.look(data, 0);
        others.extend(folders_in(data));
    }
    let Search { found, skipped } = search;
    let is_known = |other: &PathBuf| {
        let other = real(other);
        let mut found = found.iter().map(|(directory, _)| real(directory));
        skipped.iter().any(|known| overlap(known, &other))
            || found.any(|known| overlap(&known, &other))
    };
    others.retain(|other| !is_known(other));
    let mut song_folders = found
        .iter()
        .map(|(directory, pack_count)| propose(&config.data_dirs, directory, *pack_count))
        .collect::<Vec<_>>();
    song_folders.sort_by_key(|folder| std::cmp::Reverse(folder.pack_count));
    song_folders.truncate(MOST);
    others.truncate(MOST);
    DetectSongFoldersResponse {
        problems,
        song_folders,
        other_directories: others.iter().map(|other| text(other)).collect(),
        ..DetectSongFoldersResponse::default()
    }
}

/// What is wrong with a data directory itself.
fn problem_of(data: &Path) -> Option<Problem> {
    if let Err(error) = fs::read_dir(data) {
        let what = format!("cannot be read: {error}");
        return Some(problems::storage_failed(&text(data), &what));
    }
    check_writable(data).err().and_then(NotWritable::fault)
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

struct Search {
    /// What was added already, and the folder of our own database. All without links.
    skipped: Vec<PathBuf>,
    /// The directories with packs, and how many.
    found: Vec<(PathBuf, usize)>,
}

impl Search {
    fn look(&mut self, directory: &Path, level: usize) {
        let own = real(directory);
        if self.skipped.iter().any(|skipped| own.starts_with(skipped)) {
            return;
        }
        // The folder above all can have a game and a disk, which look like two series with packs.
        let deepest = if level == 0 { 2 } else { 3 };
        let mut looks = MOST_LOOKS;
        let is_above = self.skipped.iter().any(|skipped| skipped.starts_with(&own));
        if !is_above && has_packs(directory, deepest, &mut looks) {
            let scanned = scan(directory);
            let packs = scanned.packs.iter().filter(|pack| !pack.songs.is_empty());
            // If all are in one folder, that is the one, such as `songs` of a game.
            let inner = misplaced::only_parent(&scanned).filter(|_| level < LEVELS);
            let found = inner.unwrap_or_else(|| directory.to_owned());
            self.found.push((found, packs.count()));
            return;
        }
        if level < LEVELS {
            for folder in folders_in(directory) {
                self.look(&folder, level + 1);
            }
        }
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

/// In the order of their names, without hidden ones. Those of games count.
fn folders_in(directory: &Path) -> Vec<PathBuf> {
    let mut folders = misplaced::folders_in(directory);
    folders.retain(|folder| {
        let name = folder.file_name().unwrap_or_default().to_string_lossy();
        !name.starts_with('.') || GAMES_IN_HOME.contains(&name.as_ref())
    });
    folders
}

/// Without links, so that the same folder is not found twice.
fn real(directory: &Path) -> PathBuf {
    fs::canonicalize(directory).unwrap_or_else(|_| directory.to_owned())
}
