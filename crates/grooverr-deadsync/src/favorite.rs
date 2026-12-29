//! Reads and writes the favorite files of a profile, as DeadSync does.

use std::{
    collections::{BTreeSet, HashSet},
    fs, io,
    path::Path,
};

use deadsync_profile::{
    FAVORITED_PACKS_FILE, FAVORITED_SERIES_FILE, FAVORITES_FILE, parse_favorited_packs_content,
    parse_favorites_content, render_favorited_packs_content, render_favorites_content,
};
use grooverr_proto::v1::favorite::Type;

/// Reads the hearts of one kind from the file of a profile.
///
/// # Errors
///
/// If the file is there and cannot be read.
pub fn read_favorite(folder: &Path, kind: Type) -> io::Result<BTreeSet<String>> {
    let file = folder.join(file_name(kind));
    match fs::read_to_string(file) {
        Ok(text) => Ok(parse_favorites(kind, &text)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(BTreeSet::new()),
        Err(error) => Err(error),
    }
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
