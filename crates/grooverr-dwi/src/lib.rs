//! Converts a simfile of Dance With Intensity (`.dwi`) to one of `StepMania` (`.sm`).
//!
//! It knows only these two formats: no files, no game, and nothing else of Grooverr. The text of the format is what counts, and
//! not the code of a game (ADR-0044). What is not clear is an error with a reason, and never a guess.

mod notes;
mod tags;
mod timing;

use std::fmt::Write as _;

use notes::{Chart, Mode};
use tags::Tag;
use timing::Timing;

/// Why a `.dwi` cannot be converted, as the end of a sentence that starts with the file.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("cannot be converted: {0}")]
pub struct DwiError(String);

/// Gives the text of an `.sm` with the same charts at the same time.
///
/// `files` are the names of the files in the folder of the song. Few `.dwi` files name their music, because the game takes
/// what is there. An `.sm` must name it.
///
/// # Errors
///
/// If there is no chart, or if a tempo, a stop or a step has no clear meaning.
pub fn convert(dwi: &[u8], files: &[&str]) -> Result<String, DwiError> {
    let text = tags::decode(dwi);
    let tags = tags::read(&text);
    let timing = Timing::read(&tags)?;
    let mut charts = Vec::new();
    for tag in &tags {
        if let Some(mode) = Mode::from_tag(&tag.name) {
            charts.extend(Chart::read(mode, tag)?);
        }
    }
    if charts.is_empty() {
        return Err(DwiError("it has no steps".to_owned()));
    }
    let mut sm = String::new();
    for name in ["TITLE", "ARTIST", "GENRE"] {
        write_tag(&mut sm, name, &escape(value(&tags, name)));
    }
    let cdtitle = value(&tags, "CDTITLE");
    write_tag(
        &mut sm,
        "CDTITLE",
        &escape(named_file(cdtitle, files).unwrap_or_default()),
    );
    let music = named_file(value(&tags, "FILE"), files).or_else(|| first_sound(files));
    write_tag(&mut sm, "MUSIC", &escape(music.unwrap_or_default()));
    timing.write(&mut sm);
    for chart in &charts {
        chart.write(&mut sm);
    }
    Ok(sm)
}

fn write_tag(sm: &mut String, name: &str, value: &str) {
    writeln!(sm, "#{name}:{value};").expect("a String takes all");
}

/// The last tag with this name counts, as in the games.
fn value<'a>(tags: &'a [Tag], name: &str) -> &'a str {
    let tag = tags.iter().rfind(|tag| tag.name == name);
    tag.map_or("", |tag| tag.param(0))
}

fn escape(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        if matches!(character, '\\' | ':' | ';') {
            escaped.push('\\');
        }
        escaped.push(character);
    }
    escaped
}

/// The file in the folder that a path such as `.\music\song.mp3` means.
fn named_file<'a>(path: &str, files: &[&'a str]) -> Option<&'a str> {
    let name = path.rsplit(['/', '\\']).next().unwrap_or_default();
    let mut files = files.iter().copied();
    files.find(|file| file.eq_ignore_ascii_case(name))
}

/// The music as `ITGmania` finds it: the first sound file by name, but not an intro if there is another one.
fn first_sound<'a>(files: &[&'a str]) -> Option<&'a str> {
    let is_sound = |file: &&str| {
        let extension = file.rsplit_once('.').map(|(_, extension)| extension);
        // What macOS leaves beside each file is no music.
        !file.starts_with("._")
            && extension.is_some_and(|own| {
                let sounds = ["mp3", "oga", "ogg", "wav"];
                sounds.iter().any(|sound| own.eq_ignore_ascii_case(sound))
            })
    };
    let mut sounds = files.iter().copied().filter(is_sound).collect::<Vec<_>>();
    sounds.sort_by_key(|file| file.to_lowercase());
    let is_intro = |file: &&str| file.to_lowercase().starts_with("intro");
    match sounds.as_slice() {
        [first, second, ..] if is_intro(first) => Some(second),
        sounds => sounds.first().copied(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SONG: &str =
        "#TITLE:A: B;#ARTIST:C\\D;\n#GAP:-12;\n#BPM:140.000;\n#SINGLE:BASIC:3:80000000;";

    #[test]
    fn a_song_is_converted() {
        let sm = convert(SONG.as_bytes(), &["Song.MP3", "cover.png"]).unwrap();
        // The title ends at the first `:`, as in all games.
        assert_eq!(
            sm,
            "#TITLE:A;\n#ARTIST:C\\\\D;\n#GENRE:;\n#CDTITLE:;\n#MUSIC:Song.MP3;\n#OFFSET:0.012000;\n#BPMS:0.000000=140.000000;\n\
             #STOPS:;\n#SAMPLESTART:0.000000;\n#SAMPLELENGTH:0.000000;\n#NOTES:\n     dance-single:\n     :\n     Easy:\n     3:\n     \
             0,0,0,0,0:\n0010\n0000\n0000\n0000\n;\n"
        );
    }

    #[test]
    fn the_music_is_named() {
        let music = |file: &str, files: &[&str]| {
            let dwi = format!("#FILE:{file};{SONG}");
            let sm = convert(dwi.as_bytes(), files).unwrap();
            let start = sm.find("#MUSIC:").unwrap() + "#MUSIC:".len();
            sm[start..].split(";\n").next().unwrap().to_owned()
        };
        assert_eq!(
            music(r".\music\SONG.ogg", &["a.mp3", "Song.ogg"]),
            "Song.ogg"
        );
        assert_eq!(music("gone.mp3", &["b.ogg", "A.mp3"]), "A.mp3");
        assert_eq!(music("", &["Intro.mp3", "song.mp3"]), "song.mp3");
        assert_eq!(music("", &["intro.mp3"]), "intro.mp3");
        assert_eq!(music("", &["._a.mp3", "cover.png"]), "");
    }

    #[test]
    fn what_is_not_clear_is_an_error() {
        for (dwi, reason) in [
            ("this is no simfile", "it has no tempo"),
            ("#BPM:140;", "it has no steps"),
            ("#BPM:140;#SINGLE:BASIC:1:0000;", "it has no steps"),
            ("#BPM:0;#SINGLE:BASIC:1:80;", "`0` is not a tempo"),
            ("#BPM:fast;#SINGLE:BASIC:1:80;", "`fast` is not a tempo"),
        ] {
            let error = convert(dwi.as_bytes(), &[]).unwrap_err();
            assert_eq!(error, DwiError(reason.to_owned()));
        }
    }
}
