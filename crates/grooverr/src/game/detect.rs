//! Looks for the data folders of games in what Grooverr can see (ADR-0055). It only proposes.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

use grooverr_proto::v1::{DetectGamesResponse, Game, game::Type};

use super::{Folders, name_of, read_profile};
use crate::server::{
    config::Config,
    directory::{MOST, folders_in, search},
};

/// Looks in each of the data directories, and two levels down.
pub(super) fn detect(config: &Config, added: &[Game]) -> DetectGamesResponse {
    let added = added.iter().filter_map(|game| game.directory.as_ref());
    let search = search(config, added.map(PathBuf::from), |directory, _, _| {
        Some((directory.to_owned(), game_in(directory)?))
    });
    let mut names = HashSet::new();
    let found = search.found.iter().take(MOST);
    DetectGamesResponse {
        games: found
            .map(|(_, folders)| propose(config, folders, &mut names))
            .collect(),
        problems: search.problems,
        other_directories: search.other_directories,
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
