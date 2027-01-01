//! Files that have other values than the maker wrote: simfiles with another `#OFFSET`, and `Pack.ini` (ADR-0051).

use std::path::Path;

use deadsync_simfile::sync_offset::shift_simfile_offsets;
use rssp::parse::{extract_sections, parse_offset_seconds};

/// ITG packs are made for a game that plays this much too late.
pub const ITG_OFFSET_SECONDS: f32 = 0.009;

const OFFSET_TAG: &[u8] = b"#OFFSET:";

/// A simfile whose offset cannot be moved.
#[derive(Debug, thiserror::Error)]
#[error("has an offset that cannot be corrected: {0}")]
pub struct OffsetError(String);

/// If a game can read its steps from this file. DeadSync does not take what macOS leaves beside each file, as `._song.sm`.
#[must_use]
pub fn is_simfile(file: &Path) -> bool {
    let is_hidden = file
        .file_name()
        .is_some_and(|name| name.as_encoded_bytes().starts_with(b"._"));
    !is_hidden && has_extension(file, &["ssc", "sm"])
}

/// If the file makes its folder a song, also when DeadSync cannot read it.
#[must_use]
pub fn is_any_simfile(file: &Path) -> bool {
    is_simfile(file) || has_extension(file, &["dwi", "sma"])
}

fn has_extension(file: &Path, extensions: &[&str]) -> bool {
    file.extension()
        .is_some_and(|own| extensions.iter().any(|one| own.eq_ignore_ascii_case(one)))
}

/// Moves each `#OFFSET` in a simfile, also those of single charts, as DeadSync does: to 1 ms.
///
/// # Errors
///
/// If one of them is not a number.
pub fn move_offsets(simfile: &[u8], seconds: f32) -> Result<Vec<u8>, OffsetError> {
    let (moved, _) =
        shift_simfile_offsets(&close_offsets(simfile), seconds).map_err(OffsetError)?;
    Ok(moved)
}

/// The `#OFFSET` of the song, as DeadSync reads it: 0 if it has none.
///
/// # Errors
///
/// If it is not a simfile.
pub fn offset_in(simfile: &[u8], extension: &str) -> Result<f64, OffsetError> {
    let tags =
        extract_sections(simfile, extension).map_err(|error| OffsetError(error.to_string()))?;
    Ok(parse_offset_seconds(tags.offset))
}

/// If two simfiles are the same but for the values of their `#OFFSET`.
#[must_use]
pub fn differ_only_in_offsets(one: &[u8], other: &[u8]) -> bool {
    without_offsets(one) == without_offsets(other)
}

/// The simfile without its `#OFFSET`, each with the end of its line: [`move_offsets`] adds such a line if there is none.
fn without_offsets(simfile: &[u8]) -> Vec<u8> {
    let simfile = close_offsets(simfile);
    let mut kept = Vec::with_capacity(simfile.len());
    let mut rest = simfile.as_slice();
    while let Some((first, after)) = rest.split_first() {
        let start = rest.get(..OFFSET_TAG.len()).unwrap_or_default();
        let is_tag = start.eq_ignore_ascii_case(OFFSET_TAG);
        let end = is_tag.then(|| rest.iter().position(|byte| *byte == b';'));
        if let Some(end) = end.flatten() {
            rest = &rest[end + 1..];
            rest = rest.strip_prefix(b"\r").unwrap_or(rest);
            rest = rest.strip_prefix(b"\n").unwrap_or(rest);
        } else {
            kept.push(*first);
            rest = after;
        }
    }
    kept
}

/// Adds the `;` that some simfiles lack after an offset. DeadSync ends the value at the next line with a `#` when it reads the
/// file, but not when it corrects it.
fn close_offsets(simfile: &[u8]) -> Vec<u8> {
    let mut closed = Vec::with_capacity(simfile.len() + 1);
    let mut lines = simfile.split_inclusive(|byte| *byte == b'\n').peekable();
    while let Some(line) = lines.next() {
        let has_tag = line
            .trim_ascii_start()
            .get(..OFFSET_TAG.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(OFFSET_TAG));
        let next_is_tag = lines
            .peek()
            .is_some_and(|next| next.trim_ascii_start().starts_with(b"#"));
        if has_tag && next_is_tag && !line.contains(&b';') {
            let value = line.trim_ascii_end();
            closed.extend_from_slice(value);
            closed.push(b';');
            closed.extend_from_slice(&line[value.len()..]);
        } else {
            closed.extend_from_slice(line);
        }
    }
    closed
}

/// `Pack.ini` with these values, such as `("Series", "ITL")`. All else stays as it is, and so does the complete file if it has
/// them already.
///
/// DeadSync ignores a file without a version or in another encoding. Then its lines do not count, and must not start to, so the
/// new one has only these values.
#[must_use]
pub fn edit_pack_ini(original: &[u8], values: &[(&str, String)]) -> Vec<u8> {
    let text = text_that_counts(original);
    let mut wrong = values
        .iter()
        .filter(|(key, value)| value_of(text, key) != Some(value.as_str()))
        .collect::<Vec<_>>();
    if wrong.is_empty() {
        return original.to_owned();
    }
    let end = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let text = if text.is_empty() {
        "[Group]\nVersion=1\n"
    } else {
        text
    };
    // The last line with a key counts, so all of them get the new value.
    let mut edited = String::new();
    let mut after_heading = None;
    for line in lines(text) {
        let edit = line
            .entry
            .and_then(|(own, _)| values.iter().find(|(key, _)| own.eq_ignore_ascii_case(key)));
        match edit {
            Some((key, value)) => {
                edited.extend([*key, "=", value.as_str(), end]);
                wrong.retain(|(other, _)| other != key);
            }
            None => edited.push_str(line.text),
        }
        if line.is_heading && after_heading.is_none() {
            after_heading = Some(edited.len());
        }
    }
    let missing = wrong
        .iter()
        .map(|(key, value)| format!("{key}={value}{end}"));
    // There is always a heading, because the version is below it.
    edited.insert_str(
        after_heading.unwrap_or_default(),
        &missing.collect::<String>(),
    );
    edited.into_bytes()
}

/// The series that `Pack.ini` states, with the number of its place.
#[must_use]
pub fn series_in(pack_ini: &[u8]) -> Option<&str> {
    value_of(text_that_counts(pack_ini), "Series").filter(|series| !series.is_empty())
}

/// A line of `Pack.ini`.
struct Line<'a> {
    /// With its end.
    text: &'a str,
    /// It is `[Group]`.
    is_heading: bool,
    /// The key and the value of a line below `[Group]`.
    entry: Option<(&'a str, &'a str)>,
}

/// As DeadSync reads them.
fn lines(text: &str) -> impl Iterator<Item = Line<'_>> {
    let mut in_group = false;
    text.split_inclusive('\n').map(move |text| {
        let line = text.strip_prefix('\u{feff}').unwrap_or(text).trim();
        let heading = line
            .strip_prefix('[')
            .and_then(|line| line.strip_suffix(']'));
        if let Some(heading) = heading {
            in_group = heading.trim().eq_ignore_ascii_case("group");
        }
        let counts = in_group && heading.is_none() && !line.starts_with([';', '#']);
        let entry = line.split_once('=').filter(|_| counts);
        Line {
            text,
            is_heading: in_group && heading.is_some(),
            entry: entry.map(|(key, value)| (key.trim(), value.trim())),
        }
    })
}

/// The text of `Pack.ini`, or nothing if DeadSync ignores the file.
pub(crate) fn text_that_counts(pack_ini: &[u8]) -> &str {
    let text = str::from_utf8(pack_ini).unwrap_or_default();
    match value_of(text, "Version") {
        Some(version) if !version.is_empty() => text,
        _ => "",
    }
}

pub(crate) fn value_of<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let entries = lines(text).filter_map(|line| line.entry);
    let own = entries.filter(|(own, _)| own.eq_ignore_ascii_case(key));
    own.last().map(|(_, value)| value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(original: &str, values: &[(&str, &str)]) -> String {
        let values = values
            .iter()
            .map(|(key, value)| (*key, (*value).to_owned()))
            .collect::<Vec<_>>();
        String::from_utf8(edit_pack_ini(original.as_bytes(), &values)).unwrap()
    }

    #[test]
    fn only_the_wrong_lines_of_pack_ini_change() {
        let original = "\u{feff}[Group]\r\nVersion=1\r\nseries = Old\r\nBanner=b.png\r\n; Series=No\r\n[Other]\r\nSeries=Its own\r\n";
        assert_eq!(edit(original, &[]), original);
        assert_eq!(edit(original, &[("Series", "Old")]), original);
        assert_eq!(
            edit(original, &[("Series", "New"), ("SyncOffset", "NULL")]),
            "\u{feff}[Group]\r\nSyncOffset=NULL\r\nVersion=1\r\nSeries=New\r\nBanner=b.png\r\n; Series=No\r\n[Other]\r\n\
             Series=Its own\r\n"
        );
    }

    #[test]
    fn the_last_line_of_a_key_counts() {
        let original = "[Group]\nVersion=1\nYear=2020\nYear=2021";
        assert_eq!(edit(original, &[("Year", "2021")]), original);
        assert_eq!(
            edit(original, &[("Year", "2020")]),
            "[Group]\nVersion=1\nYear=2020\nYear=2020\n"
        );
    }

    #[test]
    fn lines_that_the_game_ignores_do_not_start_to_count() {
        assert_eq!(edit("", &[]), "");
        for original in ["", "[Group]\nDisplayTitle=Never shown\n", "Version=1\n"] {
            assert_eq!(edit(original, &[]), original);
            assert_eq!(
                edit(original, &[("SyncOffset", "ITG")]),
                "[Group]\nSyncOffset=ITG\nVersion=1\n"
            );
        }
        let latin = b"[Group]\nVersion=1\nDisplayTitle=\xe9\n";
        assert_eq!(edit_pack_ini(latin, &[]), latin);
    }

    #[test]
    fn each_offset_moves() {
        let simfile = "#TITLE:A;\r\n#OFFSET:0.009;\r\n#NOTEDATA:;\r\n#offset: -0.100;\r\n";
        assert_eq!(
            move_offsets(simfile.as_bytes(), -0.009).unwrap(),
            b"#TITLE:A;\r\n#OFFSET:0.000;\r\n#NOTEDATA:;\r\n#offset: -0.109;\r\n"
        );
        // Without one, it is 0.
        assert_eq!(
            move_offsets(b"#TITLE:A;\n", 0.009).unwrap(),
            b"#OFFSET:0.009;\n#TITLE:A;\n"
        );
        move_offsets(b"#OFFSET:abc;", 0.009).unwrap_err();
        // A line that is not closed.
        assert_eq!(
            move_offsets(b"#OFFSET:-0.017\r\n#SAMPLESTART:68.713;\r\n", 0.009).unwrap(),
            b"#OFFSET:-0.008;\r\n#SAMPLESTART:68.713;\r\n"
        );
    }

    #[test]
    fn other_offsets_are_no_other_simfile() {
        let simfile =
            "\u{feff}#TITLE:A;\r\n#OFFSET:0.009;\r\n#NOTEDATA:;\r\n#offset: -0.1;\r\n".as_bytes();
        assert!((offset_in(simfile, "ssc").unwrap() - 0.009).abs() < 1e-6);
        let moved = move_offsets(simfile, 0.5).unwrap();
        assert!(differ_only_in_offsets(simfile, &moved));
        let other = String::from_utf8(moved)
            .unwrap()
            .replace("TITLE:A", "TITLE:B");
        assert!(!differ_only_in_offsets(simfile, other.as_bytes()));
        // One that gets its first offset.
        let simfile = b"#TITLE:A;\n";
        assert!(offset_in(simfile, "sm").unwrap().abs() < 1e-9);
        assert!(differ_only_in_offsets(
            simfile,
            &move_offsets(simfile, 0.009).unwrap()
        ));
    }

    #[test]
    fn a_file_of_macos_is_no_simfile() {
        let files = ["song.sm", "Song.SSC", "._song.sm", "song.dwi", "song.ogg"];
        let found =
            files.map(|file| (is_simfile(Path::new(file)), is_any_simfile(Path::new(file))));
        assert_eq!(
            found,
            [
                (true, true),
                (true, true),
                (false, false),
                (false, true),
                (false, false)
            ]
        );
    }
}
