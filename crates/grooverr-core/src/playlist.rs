//! The file of a playlist, as DeadSync reads it: `playlists/<name>.txt`.
//!
//! ```text
//! ---Warm up
//! In The Groove/Anubis
//! ```
//!
//! A line that we do not know stays as it is, so an edit loses nothing.

/// A line of the file. Empty lines have no meaning, and are not kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    /// `---` and the name of a section.
    Section(String),
    /// A song, or something that we do not know, such as `In The Groove/*`.
    Song(String),
}

/// The lines of a file.
#[must_use]
pub fn parse(text: &str) -> Vec<Line> {
    text.lines()
        // Some editors put this mark at the start. DeadSync does not remove it, and it is not part of a name.
        .map(|line| line.trim_start_matches('\u{feff}').trim())
        .filter(|line| !line.is_empty())
        .map(|line| match line.strip_prefix("---") {
            Some(name) => Line::Section(name.trim().to_owned()),
            None => Line::Song(line.to_owned()),
        })
        .collect()
}

/// The text of a file.
#[must_use]
pub fn render(lines: &[Line]) -> String {
    lines
        .iter()
        .map(|line| match line {
            Line::Section(name) => format!("---{name}\n"),
            Line::Song(song) => format!("{song}\n"),
        })
        .collect()
}

/// The line of a song.
#[must_use]
pub fn song_line(pack_folder: &str, song_folder: &str) -> String {
    // A pack can start as a section does. The game leaves out a `/` before it.
    let start = if pack_folder.starts_with("---") {
        "/"
    } else {
        ""
    };
    format!("{start}{pack_folder}/{song_folder}")
}

/// The folders of the pack and the song: the last two parts of the line. Nothing if the line is not one song.
///
/// DeadSync compares them without the capitals of A to Z.
#[must_use]
pub fn folders(line: &str) -> Option<(&str, &str)> {
    let mut parts = line.rsplit(['/', '\\']).filter(|part| !part.is_empty());
    let song = parts.next()?.trim();
    let pack = parts.next()?.trim();
    (song != "*").then_some((pack, song))
}

/// Puts a song at the end of a section, and makes the section if it is not there. An empty name is the last section.
///
/// Nothing changes if the song is on the list already.
pub fn add(lines: &mut Vec<Line>, section: &str, song: &str) {
    if lines.iter().any(|line| is_song(line, song)) {
        return;
    }
    let start = lines
        .iter()
        .position(|line| matches!(line, Line::Section(name) if name == section));
    let end = match start {
        _ if section.is_empty() => lines.len(),
        Some(start) => end_of_section(lines, start),
        None => {
            lines.push(Line::Section(section.to_owned()));
            lines.len()
        }
    };
    lines.insert(end, Line::Song(song.to_owned()));
}

/// Takes a song off the list, wherever it is. Its section stays.
pub fn remove(lines: &mut Vec<Line>, song: &str) {
    lines.retain(|line| !is_song(line, song));
}

fn end_of_section(lines: &[Line], start: usize) -> usize {
    let after = &lines[start + 1..];
    let length = after
        .iter()
        .position(|line| matches!(line, Line::Section(_)))
        .unwrap_or(after.len());
    start + 1 + length
}

/// If the line is the song, as DeadSync compares them.
fn is_song(line: &Line, song: &str) -> bool {
    let Line::Song(line) = line else {
        return false;
    };
    match (folders(line), folders(song)) {
        (Some((pack, name)), Some((other_pack, other_name))) => {
            pack.eq_ignore_ascii_case(other_pack) && name.eq_ignore_ascii_case(other_name)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "Pack/First\n---Warm up\nPack/One\nPack/*\n---Hard\nPack/Two\n";

    #[test]
    fn a_file_stays_as_it_is() {
        assert_eq!(render(&parse(FILE)), FILE);
    }

    #[test]
    fn spaces_and_empty_lines_are_not_kept() {
        let messy = "\u{feff}--- Warm up \r\n\r\n  Pack/One  \r\n";
        assert_eq!(render(&parse(messy)), "---Warm up\nPack/One\n");
    }

    #[test]
    fn the_last_two_parts_are_the_folders() {
        assert_eq!(folders("Pack/Song"), Some(("Pack", "Song")));
        assert_eq!(folders("Songs\\Pack\\Song\\"), Some(("Pack", "Song")));
        assert_eq!(folders("Pack/*"), None);
        assert_eq!(folders("Song"), None);
    }

    #[test]
    fn a_song_goes_to_the_end_of_its_section() {
        for (section, expected) in [
            (
                "Warm up",
                "Pack/First\n---Warm up\nPack/One\nPack/*\nPack/New\n---Hard\nPack/Two\n",
            ),
            (
                "",
                "Pack/First\n---Warm up\nPack/One\nPack/*\n---Hard\nPack/Two\nPack/New\n",
            ),
            (
                "Other",
                "Pack/First\n---Warm up\nPack/One\nPack/*\n---Hard\nPack/Two\n---Other\nPack/New\n",
            ),
        ] {
            let mut lines = parse(FILE);
            add(&mut lines, section, "Pack/New");
            assert_eq!(render(&lines), expected);
        }
    }

    #[test]
    fn a_song_is_there_only_once() {
        let mut lines = parse(FILE);
        add(&mut lines, "Hard", "pack/ONE");
        assert_eq!(render(&lines), FILE);
    }

    #[test]
    fn a_song_is_removed_everywhere() {
        let mut lines = parse("Pack/One\n---A\npack/one\nPack/Two\n");
        remove(&mut lines, "Pack/One");
        assert_eq!(render(&lines), "---A\nPack/Two\n");
    }

    #[test]
    fn a_pack_that_looks_like_a_section_is_still_a_song() {
        let line = song_line("---Best---", "Song");
        assert_eq!(parse(&line), [Line::Song(line.clone())]);
        assert_eq!(folders(&line), Some(("---Best---", "Song")));
    }
}
