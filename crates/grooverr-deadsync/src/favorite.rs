//! Reads and writes the favorite files of a profile, as DeadSync does.

use std::{
    collections::{BTreeSet, HashSet},
    fs,
    path::Path,
};

use deadsync_profile::{
    FAVORITED_PACKS_FILE, FAVORITED_SERIES_FILE, FAVORITES_FILE, parse_favorited_packs_content,
    parse_favorites_content, render_favorited_packs_content, render_favorites_content,
};
use grooverr_proto::v1::{Problem, favorite::Type, problem::Reason};

/// The hearts of one profile as its files have them.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct ReadFavorites {
    /// The hashes of the charts.
    pub charts: BTreeSet<String>,
    /// The names of the pack folders.
    pub packs: BTreeSet<String>,
    /// The names of the series.
    pub series: BTreeSet<String>,
}

/// Reads the three files of a profile. A file that is not there is empty. A file that cannot be read gives its problem.
#[must_use]
pub fn read_favorites(folder: &Path) -> (ReadFavorites, Vec<Problem>) {
    let mut problems = Vec::new();
    let (charts, problem) = read_set(folder, FAVORITES_FILE, parse_favorites_content);
    problems.extend(problem);
    let (packs, problem) = read_set(folder, FAVORITED_PACKS_FILE, parse_favorited_packs_content);
    problems.extend(problem);
    let (series, problem) = read_set(folder, FAVORITED_SERIES_FILE, parse_favorited_packs_content);
    problems.extend(problem);
    (
        ReadFavorites {
            charts,
            packs,
            series,
        },
        problems,
    )
}

/// The name of the file of one kind of heart in a profile folder.
#[must_use]
pub fn file_name(kind: Type) -> &'static str {
    match kind {
        Type::PACK => FAVORITED_PACKS_FILE,
        Type::SERIES => FAVORITED_SERIES_FILE,
        Type::CHART | Type::TYPE_UNSPECIFIED => FAVORITES_FILE,
    }
}

fn read_set(
    folder: &Path,
    name: &str,
    parse: fn(&str) -> HashSet<String>,
) -> (BTreeSet<String>, Option<Problem>) {
    let file = folder.join(name);
    match fs::read_to_string(&file) {
        Ok(text) => (parse(&text).into_iter().collect(), None),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => (BTreeSet::new(), None),
        Err(error) => {
            let file = file.display().to_string();
            let problem = Problem {
                reason: Some(Reason::INVALID_FILE.into()),
                message: Some(format!("`{file}` cannot be read: {error}.")),
                file: Some(file),
                ..Problem::default()
            };
            (BTreeSet::new(), Some(problem))
        }
    }
}

/// The values in the content of a file of one kind of heart.
#[must_use]
pub fn parse_favorites(kind: Type, text: &str) -> BTreeSet<String> {
    match kind {
        Type::CHART => parse_favorites_content(text),
        Type::PACK | Type::SERIES => parse_favorited_packs_content(text),
        Type::TYPE_UNSPECIFIED => HashSet::new(),
    }
    .into_iter()
    .collect()
}

/// The content of the file of one kind of heart.
#[must_use]
pub fn render_favorites(kind: Type, values: &BTreeSet<String>) -> Vec<u8> {
    let set = values.iter().cloned().collect::<HashSet<_>>();
    let text = match kind {
        Type::CHART => render_favorites_content(&set),
        Type::PACK | Type::SERIES => render_favorited_packs_content(&set),
        Type::TYPE_UNSPECIFIED => String::new(),
    };
    text.into_bytes()
}
