//! Looks for the data folders of games in what Grooverr can see (ADR-0055). It only proposes.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

use grooverr_proto::v1::{DetectGamesResponse, Game, game::Type};

use super::{Folders, name_of, read_profile};
use crate::server::{
    config::Config,
    directory::{folders_in, others, problem_of, real},
};

/// How many levels below a data directory it looks.
const LEVELS: usize = 2;
/// The most that the answer can have.
const MOST: usize = 100;

/// Looks in each of the data directories, and two levels down.
pub(super) fn detect(config: &Config, added: &[Game]) -> DetectGamesResponse {
    let added = added.iter().filter_map(|game| game.directory.as_ref());
    let mut skipped = added
        .map(|directory| real(Path::new(directory)))
        .collect::<Vec<_>>();
    skipped.push(real(&config.config_dir));
    let mut found = Vec::new();
    for data in &config.data_dirs {
        look(data, 0, &skipped, &mut found);
    }
    let known = found.iter().map(|folders| real(&folders.directory));
    let known = known.chain(skipped).collect::<Vec<_>>();
    found.truncate(MOST);
    let mut names = HashSet::new();
    DetectGamesResponse {
        problems: config
            .data_dirs
            .iter()
            .filter_map(|data| problem_of(&config.mounts, data))
            .collect(),
        games: found
            .iter()
            .map(|folders| propose(config, folders, &mut names))
            .collect(),
        other_directories: others(&config.data_dirs, &known, MOST),
        ..DetectGamesResponse::default()
    }
}

/// The game in a directory, if there is one.
pub(super) fn game_in(directory: &Path) -> Option<Folders> {
    let name = directory.file_name().unwrap_or_default();
    let name = name.to_string_lossy().to_lowercase();
    // Three of them look the same, so the name of the folder says which one it is.
    let other = if name.contains("outfox") {
        Type::PROJECT_OUTFOX
    } else if name.contains("stepmania") {
        Type::STEPMANIA
    } else {
        Type::ITGMANIA
    };
    let kinds = [Type::DEADSYNC, other].into_iter();
    let mut found = kinds.filter_map(|kind| Folders::find(kind, directory).ok());
    found.find(Folders::are_there)
}

fn look(directory: &Path, level: usize, skipped: &[PathBuf], found: &mut Vec<Folders>) {
    let own = real(directory);
    if skipped.iter().any(|skipped| own.starts_with(skipped)) {
        return;
    }
    if let Some(folders) = game_in(directory) {
        found.push(folders);
    } else if level < LEVELS {
        for folder in folders_in(directory) {
            look(&folder, level + 1, skipped, found);
        }
    }
}

fn propose(config: &Config, folders: &Folders, names: &mut HashSet<String>) -> Game {
    let name = name_of(folders.kind, &config.data_dirs, &folders.directory);
    let numbered = (2..).map(|number| format!("{name} {number}"));
    let mut free = std::iter::once(name.clone()).chain(numbered);
    let name = free.find(|name| names.insert(name.clone()));
    let profiles = folders_in(&folders.profiles).into_iter();
    let profiles =
        profiles.filter(|folder| matches!(read_profile(folders.kind, folder), Ok(Some(_))));
    let (writable, problems) = folders.writable();
    Game {
        display_name: name,
        r#type: Some(folders.kind.into()),
        directory: Some(folders.directory.display().to_string()),
        profile_count: i32::try_from(profiles.count()).ok(),
        writable: Some(writable),
        problems,
        ..Game::default()
    }
}
