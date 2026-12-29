//! The file of a course, as DeadSync reads it: `courses/**/*.crs`.
//!
//! The text of a rule, of an unresolved song and of the modifiers stays as the file has it, so that an edit loses nothing.

mod write;

use grooverr_proto::v1::{
    Course, Difficulty,
    course::{Entry, Level, entry::Pick},
};

pub use self::write::update;

/// The most entries of a course, as `course.proto` says.
const MAX_ENTRIES: usize = 2000;

/// What is in a course file, and the paths beside it.
#[derive(Debug, Clone, PartialEq)]
pub struct Parsed {
    /// The course. Its entries use `rule` or `unresolved_song`, and its banner and background are not set yet.
    pub course: Course,
    /// The text of `#BANNER`.
    pub banner: String,
    /// The text of `#BACKGROUND`.
    pub background: String,
}

/// The fields of a course file.
///
/// # Errors
///
/// If there is no `#COURSE`, or the file has more entries than the schema allows.
pub fn parse(bytes: &[u8]) -> Result<Parsed, String> {
    let document = Document::read(bytes);
    parse_document(&document)
}

/// The file as a list of raw bytes and tags. It is read once and written once.
#[derive(Debug)]
struct Document {
    segments: Vec<Segment>,
    line_ending: &'static str,
}

#[derive(Debug, Clone)]
enum Segment {
    Raw(Vec<u8>),
    Tag(Tag),
}

#[derive(Debug, Clone)]
struct Tag {
    /// Between `#` and `:`.
    name: Vec<u8>,
    /// Between `:` and `;`.
    value: Vec<u8>,
    /// True if the tag ends with `;`.
    closed: bool,
}

impl Tag {
    fn kind(&self) -> TagKind {
        tag_kind(&self.name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TagKind {
    Course,
    CourseTranslit,
    Scripter,
    Description,
    Banner,
    Background,
    Repeat,
    Lives,
    Meter,
    Song,
    SongSelect,
    Mods,
    Unknown,
}

impl Document {
    fn read(bytes: &[u8]) -> Self {
        let mut segments = Vec::new();
        let mut raw_start = 0;
        let mut i = 0;
        while i < bytes.len() {
            let Some(colon) = (bytes[i] == b'#')
                .then(|| bytes[i + 1..].iter().position(|&byte| byte == b':'))
                .flatten()
            else {
                i += 1;
                continue;
            };
            let colon = i + 1 + colon;
            let value_start = colon + 1;
            let value_end = terminator(bytes, value_start);
            let closed = value_end < bytes.len();
            push_raw(&mut segments, &bytes[raw_start..i]);
            segments.push(Segment::Tag(Tag {
                name: bytes[i + 1..colon].to_vec(),
                value: bytes[value_start..value_end].to_vec(),
                closed,
            }));
            i = value_end + usize::from(closed);
            raw_start = i;
        }
        push_raw(&mut segments, &bytes[raw_start..]);
        let line_ending = if bytes.windows(2).any(|pair| pair == b"\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        Self {
            segments,
            line_ending,
        }
    }

    fn tags(&self) -> impl Iterator<Item = &Tag> {
        self.segments.iter().filter_map(|segment| match segment {
            Segment::Raw(_) => None,
            Segment::Tag(tag) => Some(tag),
        })
    }
}

/// Splits raw bytes after each newline, so that one line is one range of segments.
fn push_raw(segments: &mut Vec<Segment>, bytes: &[u8]) {
    for line in bytes.split_inclusive(|&byte| byte == b'\n') {
        segments.push(Segment::Raw(line.to_vec()));
    }
}

fn tag_kind(tag: &[u8]) -> TagKind {
    const KINDS: [(&str, TagKind); 12] = [
        ("COURSE", TagKind::Course),
        ("COURSETRANSLIT", TagKind::CourseTranslit),
        ("SCRIPTER", TagKind::Scripter),
        ("DESCRIPTION", TagKind::Description),
        ("BANNER", TagKind::Banner),
        ("BACKGROUND", TagKind::Background),
        ("REPEAT", TagKind::Repeat),
        ("LIVES", TagKind::Lives),
        ("METER", TagKind::Meter),
        ("SONG", TagKind::Song),
        ("SONGSELECT", TagKind::SongSelect),
        ("MODS", TagKind::Mods),
    ];
    KINDS
        .iter()
        .find(|(name, _)| tag.eq_ignore_ascii_case(name.as_bytes()))
        .map_or(TagKind::Unknown, |(_, kind)| *kind)
}

fn parse_document(document: &Document) -> Result<Parsed, String> {
    let mut name = String::new();
    let mut translit_title = String::new();
    let mut scripter = String::new();
    let mut description = String::new();
    let mut banner = String::new();
    let mut background = String::new();
    let mut repeat = false;
    let mut lives = 0_i32;
    let mut meters = [None; 6];
    let mut entries = Vec::new();

    for tag in document.tags() {
        let value = trim(&tag.value);
        match tag.kind() {
            TagKind::Course => name = text(value),
            TagKind::CourseTranslit => translit_title = text(value),
            TagKind::Scripter => scripter = text(value),
            TagKind::Description => description = text(value),
            TagKind::Banner => banner = text(value),
            TagKind::Background => background = text(value),
            TagKind::Repeat => {
                repeat = text(value)
                    .as_bytes()
                    .windows(3)
                    .any(|window| window.eq_ignore_ascii_case(b"yes"));
            }
            TagKind::Lives => {
                lives = text(value).trim().parse::<i32>().unwrap_or(0).max(0);
            }
            TagKind::Meter => parse_meter(&text(value), &mut meters),
            TagKind::Song => entries.push(parse_song_entry(value)),
            TagKind::SongSelect => {
                if let Some(entry) = parse_song_select(value) {
                    entries.push(entry);
                }
            }
            TagKind::Mods | TagKind::Unknown => {}
        }
    }

    if name.is_empty() {
        return Err("Missing #COURSE tag".to_owned());
    }
    if entries.len() > MAX_ENTRIES {
        return Err(format!("has more than {MAX_ENTRIES} entries"));
    }
    let levels = meters
        .iter()
        .zip([
            Difficulty::BEGINNER,
            Difficulty::EASY,
            Difficulty::MEDIUM,
            Difficulty::HARD,
            Difficulty::CHALLENGE,
            Difficulty::EDIT,
        ])
        .filter_map(|(meter, difficulty)| {
            meter.map(|level| Level {
                difficulty: Some(difficulty.into()),
                level: Some(level),
                ..Level::default()
            })
        })
        .collect();
    Ok(Parsed {
        course: Course {
            display_name: non_empty(&name),
            translit_title: non_empty(&translit_title),
            scripter: non_empty(&scripter),
            description: non_empty(&description),
            levels,
            life_count: (lives > 0).then_some(lives),
            endless: Some(repeat),
            entries,
            ..Course::default()
        },
        banner,
        background,
    })
}

/// The folders of a fixed song: the pack, if the file names one, and the song.
#[must_use]
pub fn song_folders(text: &str) -> Option<(Option<String>, String)> {
    let mut parts = text
        .split(['/', '\\'])
        .map(str::trim)
        .filter(|part| !part.is_empty());
    let first = parts.next()?;
    let second = parts.next();
    if parts.next().is_some() {
        return None;
    }
    Some(match second {
        Some(song) => (Some(first.to_owned()), song.to_owned()),
        None => (None, first.to_owned()),
    })
}

/// The end of a tag value: the first `;` that is not escaped, or the end of the file.
fn terminator(bytes: &[u8], start: usize) -> usize {
    let mut at = start;
    while at < bytes.len() {
        if bytes[at] == b'\\' {
            at += 2;
        } else if bytes[at] == b';' {
            return at;
        } else {
            at += 1;
        }
    }
    bytes.len()
}

fn trim(bytes: &[u8]) -> &[u8] {
    let start = bytes
        .iter()
        .position(|byte| !byte.is_ascii_whitespace())
        .unwrap_or(bytes.len());
    let end = bytes
        .iter()
        .rposition(|byte| !byte.is_ascii_whitespace())
        .map_or(start, |end| end + 1);
    &bytes[start..end]
}

fn text(bytes: &[u8]) -> String {
    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.to_owned();
    }
    bytes.iter().map(|&byte| cp1252(byte)).collect()
}

/// Bytes that are not UTF-8 use the characters of CP1252, as the game does.
fn cp1252(byte: u8) -> char {
    const HIGH: [char; 32] = [
        '\u{20ac}', '\u{fffd}', '\u{201a}', '\u{192}', '\u{201e}', '\u{2026}', '\u{2020}',
        '\u{2021}', '\u{2c6}', '\u{2030}', '\u{160}', '\u{2039}', '\u{152}', '\u{fffd}', '\u{17d}',
        '\u{fffd}', '\u{fffd}', '\u{2018}', '\u{2019}', '\u{201c}', '\u{201d}', '\u{2022}',
        '\u{2013}', '\u{2014}', '\u{2dc}', '\u{2122}', '\u{161}', '\u{203a}', '\u{153}',
        '\u{fffd}', '\u{17e}', '\u{178}',
    ];
    match byte {
        0x80..=0x9f => HIGH[usize::from(byte - 0x80)],
        _ => char::from(byte),
    }
}

fn split_unescaped(text: &[u8], delimiter: u8, most: usize) -> Vec<&[u8]> {
    let mut fields = Vec::new();
    let mut start = 0;
    let mut backslashes = 0;
    for (i, &byte) in text.iter().enumerate() {
        if byte == b'\\' {
            backslashes += 1;
            continue;
        }
        if byte == delimiter && backslashes % 2 == 0 && fields.len() + 1 < most {
            fields.push(&text[start..i]);
            start = i + 1;
        }
        backslashes = 0;
    }
    fields.push(&text[start..]);
    fields
}

fn non_empty(text: &str) -> Option<String> {
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

fn parse_song_entry(value: &[u8]) -> Entry {
    let fields = split_unescaped(value, b':', 3);
    let field = |at: usize| fields.get(at).copied().unwrap_or_default();
    let song = text(trim(field(0)));
    let steps = text(trim(field(1)));
    let modifiers = non_empty(&text(trim(field(2))));
    let (difficulty, min_level, max_level) = match steps_difficulty(&steps) {
        Some(difficulty) => (Some(difficulty.into()), None, None),
        None => match steps_range(&steps) {
            Some((low, high)) => (None, Some(low), Some(high)),
            None => (None, None, None),
        },
    };
    Entry {
        pick: Some(parse_pick(&song)),
        difficulty,
        min_level,
        max_level,
        modifiers,
        ..Entry::default()
    }
}

fn parse_pick(song: &str) -> Pick {
    if song == "*" || sort_pick_place(song).is_some() || is_random_group(song) {
        return Pick::Rule(song.to_owned());
    }
    Pick::UnresolvedSong(song.to_owned())
}

/// The place of `BEST3`, `WORST3`, `GRADEBEST3` or `GRADEWORST3`, if the rule is one of them.
fn sort_pick_place(rule: &str) -> Option<i32> {
    let rest = [
        rule.strip_prefix("GRADEBEST"),
        rule.strip_prefix("GRADEWORST"),
        rule.strip_prefix("BEST"),
        rule.strip_prefix("WORST"),
    ]
    .into_iter()
    .flatten()
    .next()?;
    rest.trim().parse::<i32>().ok()
}

fn is_random_group(song: &str) -> bool {
    song.strip_suffix("/*")
        .or_else(|| song.strip_suffix("\\*"))
        .is_some_and(|group| !group.trim().is_empty())
}

fn steps_difficulty(text: &str) -> Option<Difficulty> {
    let text = text.trim();
    let is = |names: &[&str]| names.iter().any(|name| text.eq_ignore_ascii_case(name));
    if text.eq_ignore_ascii_case("beginner") {
        Some(Difficulty::BEGINNER)
    } else if is(&["easy", "basic", "light"]) {
        Some(Difficulty::EASY)
    } else if is(&["medium", "another", "trick", "standard", "difficult"]) {
        Some(Difficulty::MEDIUM)
    } else if is(&["hard", "ssr", "maniac", "heavy"]) {
        Some(Difficulty::HARD)
    } else if is(&["challenge", "expert", "oni", "smaniac"]) {
        Some(Difficulty::CHALLENGE)
    } else if text.eq_ignore_ascii_case("edit") {
        Some(Difficulty::EDIT)
    } else {
        None
    }
}

/// A difficulty name, as the game reads it in a rule or a meter.
fn course_difficulty(text: &str) -> Option<Difficulty> {
    let text = text.trim();
    let is = |names: &[&str]| names.iter().any(|name| text.eq_ignore_ascii_case(name));
    if text.eq_ignore_ascii_case("beginner") {
        Some(Difficulty::BEGINNER)
    } else if is(&["easy", "basic", "light"]) {
        Some(Difficulty::EASY)
    } else if is(&["regular", "medium", "another", "trick", "standard"]) {
        Some(Difficulty::MEDIUM)
    } else if is(&["difficult", "hard", "ssr", "maniac", "heavy"]) {
        Some(Difficulty::HARD)
    } else if is(&["challenge", "expert", "oni", "smaniac"]) {
        Some(Difficulty::CHALLENGE)
    } else if text.eq_ignore_ascii_case("edit") {
        Some(Difficulty::EDIT)
    } else {
        None
    }
}

fn steps_range(text: &str) -> Option<(i32, i32)> {
    let text = text.trim();
    let (low, high) = text.split_once("..").unwrap_or((text, text));
    Some((low.trim().parse().ok()?, high.trim().parse().ok()?))
}

fn meter_slot(difficulty: Difficulty) -> usize {
    // The enum starts at 1, and UNSPECIFIED is not a slot.
    (difficulty as usize) - 1
}

fn parse_meter(value: &str, meters: &mut [Option<i32>; 6]) {
    let fields = split_unescaped(value.as_bytes(), b':', usize::MAX);
    if fields.len() == 1 {
        let meter = value.trim().parse::<i32>().unwrap_or(0).max(0);
        meters[meter_slot(Difficulty::MEDIUM)] = Some(meter);
        return;
    }
    for pair in fields.as_chunks::<2>().0 {
        let difficulty = text(pair[0]);
        let Some(difficulty) = course_difficulty(&difficulty) else {
            continue;
        };
        if let Ok(meter) = text(pair[1]).trim().parse::<i32>() {
            meters[meter_slot(difficulty)] = Some(meter.max(0));
        }
    }
}

fn parse_song_select(value: &[u8]) -> Option<Entry> {
    let raw = text(trim(value));
    let raw = raw.trim();
    let mut entry = Entry::default();
    let mut kept = Vec::new();
    let mut valid = true;
    for param in split_unescaped(raw.as_bytes(), b':', usize::MAX) {
        if raw.is_empty() {
            break;
        }
        let param = std::str::from_utf8(param).ok()?;
        let pair = split_unescaped(param.as_bytes(), b'=', usize::MAX);
        let [name, arg] = pair.as_slice() else {
            valid = false;
            break;
        };
        let name = std::str::from_utf8(name).ok()?.trim();
        let arg = std::str::from_utf8(arg).ok()?;
        if name.eq_ignore_ascii_case("GAINLIVES") {
            entry.gain_life_count = Some(arg.trim().parse::<i32>().unwrap_or(0).max(0));
        } else if name.eq_ignore_ascii_case("GAINSECONDS") {
            entry.gain_seconds = Some(arg.trim().parse::<i32>().unwrap_or(0).max(0));
        } else if name.eq_ignore_ascii_case("MODS") {
            entry.modifiers = non_empty(arg);
        } else {
            kept.push(param);
            valid = if name.eq_ignore_ascii_case("TITLE")
                || name.eq_ignore_ascii_case("GROUP")
                || name.eq_ignore_ascii_case("ARTIST")
                || name.eq_ignore_ascii_case("GENRE")
            {
                !arg.is_empty()
            } else if name.eq_ignore_ascii_case("DIFFICULTY") {
                true
            } else if name.eq_ignore_ascii_case("METER")
                || name.eq_ignore_ascii_case("BPMRANGE")
                || name.eq_ignore_ascii_case("DURATION")
            {
                check_range(name, arg).is_ok()
            } else if name.eq_ignore_ascii_case("SORT") {
                sort_ok(arg)
            } else {
                true
            };
        }
        if !valid {
            break;
        }
    }
    if !valid {
        return None;
    }
    entry.pick = Some(Pick::Rule(kept.join(":")));
    Some(entry)
}

fn check_range(name: &str, value: &str) -> Result<(), String> {
    if value.is_empty() {
        return Err(format!(
            "`{name}` needs a number, or two with `-` between them."
        ));
    }
    let mut parts = value.split('-');
    let first = parts
        .next()
        .and_then(|part| part.trim().parse::<f64>().ok())
        .filter(|number| number.is_finite())
        .ok_or_else(|| format!("`{name}` must start with a number."))?;
    let last = match parts.next() {
        Some(part) => part
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|number| number.is_finite())
            .ok_or_else(|| format!("`{name}` must end with a number."))?,
        None => first,
    };
    if parts.next().is_some() {
        return Err(format!(
            "`{name}` must be one number, or two with `-` between them."
        ));
    }
    if first > last {
        return Err(format!(
            "`{name}` must not have a higher first number than last."
        ));
    }
    Ok(())
}

fn sort_ok(value: &str) -> bool {
    let pair = split_unescaped(value.as_bytes(), b',', usize::MAX);
    let [sort, _] = pair.as_slice() else {
        return false;
    };
    let sort = std::str::from_utf8(sort).unwrap_or_default().trim();
    [
        "randomize",
        "mostplays",
        "best",
        "fewestplays",
        "worst",
        "topgrades",
        "gradebest",
        "lowestgrades",
        "gradeworst",
    ]
    .iter()
    .any(|known| sort.eq_ignore_ascii_case(known))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_is_read_and_edges_are_wrong() {
        let file = "#COURSE:Sample;\r\n#COURSETRANSLIT:Sample Latin;\r\n#SCRIPTER:Someone;\r\n\
            #DESCRIPTION:A course;\r\n#LIVES:3;\r\n#REPEAT:yes;\r\n#METER:Hard:8;\r\n#METER:Challenge:10;\r\n\
            #BANNER:cover.png;\r\n#BACKGROUND:bg.png;\r\n\
            #SONG:Pack/One:Hard:1.5x,showcourse;\r\n#SONG:Pack/Two:8..10:nodifficult;\r\n\
            #SONG:*:Challenge:showcourse;\r\n\
            #SONGSELECT:TITLE=thank u\\, next\\: live:GROUP=Pack:METER=7-9:SORT=FewestPlays,2:MODS=2x:GAINLIVES=2:GAINSECONDS=15;\r\n";
        let parsed = parse(file.as_bytes()).unwrap();
        let course = parsed.course;
        assert_eq!(course.display_name.as_deref(), Some("Sample"));
        assert_eq!(course.translit_title.as_deref(), Some("Sample Latin"));
        assert_eq!(course.scripter.as_deref(), Some("Someone"));
        assert_eq!(course.description.as_deref(), Some("A course"));
        assert_eq!(course.life_count, Some(3));
        assert_eq!(course.endless, Some(true));
        assert_eq!(course.levels.len(), 2);
        assert_eq!(course.entries.len(), 4);
        assert_eq!(parsed.banner, "cover.png");
        assert_eq!(parsed.background, "bg.png");
        let picks: Vec<_> = course
            .entries
            .iter()
            .map(|entry| entry.pick.clone().unwrap())
            .collect();
        assert_eq!(
            picks,
            [
                Pick::UnresolvedSong("Pack/One".to_owned()),
                Pick::UnresolvedSong("Pack/Two".to_owned()),
                Pick::Rule("*".to_owned()),
                Pick::Rule(
                    "TITLE=thank u\\, next\\: live:GROUP=Pack:METER=7-9:SORT=FewestPlays,2"
                        .to_owned()
                ),
            ]
        );
        assert_eq!(course.entries[0].difficulty.unwrap().to_i32(), 4);
        assert_eq!(
            course.entries[0].modifiers.as_deref(),
            Some("1.5x,showcourse")
        );
        assert_eq!(
            (course.entries[1].min_level, course.entries[1].max_level),
            (Some(8), Some(10))
        );
        assert_eq!(course.entries[3].gain_life_count, Some(2));
        assert_eq!(course.entries[3].gain_seconds, Some(15));
        assert_eq!(course.entries[3].modifiers.as_deref(), Some("2x"));
        assert_eq!(
            song_folders("Pack\\One"),
            Some((Some("Pack".to_owned()), "One".to_owned()))
        );
        assert_eq!(song_folders("One"), Some((None, "One".to_owned())));

        let missing = parse(b"#SONG:Pack/One:Hard:;").unwrap_err();
        assert_eq!(missing, "Missing #COURSE tag");
        let many = format!(
            "#COURSE:Many;\n{}",
            "#SONG:Pack/One:Hard:;\n".repeat(MAX_ENTRIES + 1)
        );
        assert_eq!(
            parse(many.as_bytes()).unwrap_err(),
            "has more than 2000 entries"
        );
    }
}
