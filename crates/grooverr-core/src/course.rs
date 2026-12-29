//! The file of a course, as DeadSync reads it: `courses/**/*.crs`.
//!
//! The text of a rule, of an unresolved song and of the modifiers stays as the file has it, so that an edit loses nothing.

use std::collections::HashMap;

use grooverr_proto::v1::{
    Course, Difficulty,
    course::{Entry, Level, entry::Pick},
};

/// The most entries of a course, as `course.proto` says.
const MAX_ENTRIES: usize = 2000;

/// The folders of a song: pack and song.
type Folders = (String, String);

/// The folders of the songs that an update names, by API path.
type Songs = HashMap<String, Folders>;

/// One field that is wrong, and what is wrong.
type FieldMistake = (String, String);

/// What an update wrote, and the fields that changed.
type Changes = (Vec<u8>, Vec<String>);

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

/// The file with its tags, and the exact bytes around them.
#[derive(Debug, Clone)]
struct Document {
    bytes: Vec<u8>,
    tags: Vec<Tag>,
    line_ending: &'static str,
}

#[derive(Debug, Clone)]
struct Tag {
    kind: TagKind,
    /// From `#` to after `;`, in the raw bytes.
    start: usize,
    end: usize,
    /// Between `:` and `;`, in the raw bytes.
    value_start: usize,
    value_end: usize,
    /// The bytes of the value as the reader sees them, without `//` comments.
    value: Vec<u8>,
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
        let mut visible = Vec::with_capacity(bytes.len());
        let mut origin = Vec::with_capacity(bytes.len() + 1);
        let mut start = 0;
        while start < bytes.len() {
            let end = bytes[start..]
                .iter()
                .position(|&byte| byte == b'\n')
                .map_or(bytes.len(), |at| start + at + 1);
            let line = &bytes[start..end];
            let comment = line
                .windows(2)
                .position(|pair| pair == b"//")
                .unwrap_or(line.len());
            for (at, &byte) in line[..comment].iter().enumerate() {
                visible.push(byte);
                origin.push(start + at);
            }
            if comment < line.len() {
                // The reader drops a comment and keeps a line end, as `without_comments` did.
                visible.push(b'\n');
                origin.push(end);
            }
            start = end;
        }
        origin.push(bytes.len());

        let mut tags = Vec::new();
        let mut i = 0;
        while i < visible.len() {
            if visible[i] != b'#' {
                i += 1;
                continue;
            }
            let Some(colon) = visible[i + 1..].iter().position(|&byte| byte == b':') else {
                i += 1;
                continue;
            };
            let colon = i + 1 + colon;
            let tag = &visible[i + 1..colon];
            let value_start = colon + 1;
            let (value_end, next) = terminator(&visible, value_start);
            let consumed = value_start + next;
            let kind = tag_kind(tag);
            tags.push(Tag {
                kind,
                start: origin[i],
                end: origin[consumed],
                value_start: origin[value_start],
                value_end: origin[value_end],
                value: visible[value_start..value_end].to_vec(),
            });
            i = consumed;
        }
        let line_ending = if bytes.windows(2).any(|pair| pair == b"\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        Self {
            bytes: bytes.to_vec(),
            tags,
            line_ending,
        }
    }

    fn refresh(&mut self) {
        *self = Self::read(&self.bytes);
    }

    fn apply(&mut self, edits: Vec<Edit>) {
        apply_edits(&mut self.bytes, edits);
        self.refresh();
    }

    fn tags(&self, kind: TagKind) -> Vec<Tag> {
        self.tags
            .iter()
            .filter(|tag| tag.kind == kind)
            .cloned()
            .collect()
    }
}

#[derive(Debug, Clone)]
struct Edit {
    start: usize,
    end: usize,
    text: Vec<u8>,
}

fn apply_edits(bytes: &mut Vec<u8>, mut edits: Vec<Edit>) {
    edits.sort_by(|a, b| b.start.cmp(&a.start).then_with(|| b.end.cmp(&a.end)));
    let mut last_start = usize::MAX;
    for edit in edits {
        assert!(edit.end <= last_start, "two edits overlap");
        bytes.splice(edit.start..edit.end, edit.text);
        last_start = edit.start;
    }
}

fn line_start(bytes: &[u8], at: usize) -> usize {
    bytes[..at]
        .iter()
        .rposition(|&byte| byte == b'\n')
        .map_or(0, |line| line + 1)
}

fn line_end_after(bytes: &[u8], at: usize) -> usize {
    bytes[at..]
        .iter()
        .position(|&byte| byte == b'\n')
        .map_or(bytes.len(), |end| at + end + 1)
}

fn line_removal(bytes: &[u8], tag: &Tag) -> Edit {
    let start = line_start(bytes, tag.start);
    let mut end = tag.end;
    while end < bytes.len() && matches!(bytes[end], b' ' | b'\t' | b'\r') {
        end += 1;
    }
    let before = bytes[start..tag.start]
        .iter()
        .all(|byte| matches!(byte, b' ' | b'\t'));
    let after = bytes[tag.end..end]
        .iter()
        .all(|byte| matches!(byte, b' ' | b'\t' | b'\r'));
    if before && after && (end == bytes.len() || bytes[end] == b'\n') {
        let end = if end < bytes.len() { end + 1 } else { end };
        Edit {
            start,
            end,
            text: Vec::new(),
        }
    } else {
        Edit {
            start: tag.start,
            end: tag.end,
            text: Vec::new(),
        }
    }
}

fn tag_kind(tag: &[u8]) -> TagKind {
    if tag.eq_ignore_ascii_case(b"COURSE") {
        TagKind::Course
    } else if tag.eq_ignore_ascii_case(b"COURSETRANSLIT") {
        TagKind::CourseTranslit
    } else if tag.eq_ignore_ascii_case(b"SCRIPTER") {
        TagKind::Scripter
    } else if tag.eq_ignore_ascii_case(b"DESCRIPTION") {
        TagKind::Description
    } else if tag.eq_ignore_ascii_case(b"BANNER") {
        TagKind::Banner
    } else if tag.eq_ignore_ascii_case(b"BACKGROUND") {
        TagKind::Background
    } else if tag.eq_ignore_ascii_case(b"REPEAT") {
        TagKind::Repeat
    } else if tag.eq_ignore_ascii_case(b"LIVES") {
        TagKind::Lives
    } else if tag.eq_ignore_ascii_case(b"METER") {
        TagKind::Meter
    } else if tag.eq_ignore_ascii_case(b"SONG") {
        TagKind::Song
    } else if tag.eq_ignore_ascii_case(b"SONGSELECT") {
        TagKind::SongSelect
    } else if tag.eq_ignore_ascii_case(b"MODS") {
        TagKind::Mods
    } else {
        TagKind::Unknown
    }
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

    for tag in &document.tags {
        let value = trim(&tag.value);
        match tag.kind {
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

/// Changes the masked fields of a course file. `old` is empty for a new course.
///
/// `songs` maps the path of an API song to its pack and song folders.
///
/// # Errors
///
/// Every field that is wrong, with a path in the course, such as `entries[2].rule`.
pub fn update(
    old: &[u8],
    course: &Course,
    fields: &[String],
    songs: &Songs,
) -> Result<Changes, Vec<FieldMistake>> {
    let creating = old.is_empty();
    let old_course = if creating {
        Course::default()
    } else {
        parse(old)
            .map_err(|reason| vec![(String::new(), reason)])?
            .course
    };
    let has = |name: &str| fields.iter().any(|field| field == name);
    let old_entries = old_course.entries.clone();
    let picked = match_entries(&course.entries, &old_entries, songs);

    let mut mistakes = validate(course, fields, &picked, &old_entries, songs);
    if !mistakes.is_empty() {
        mistakes.sort_by(|a, b| a.0.cmp(&b.0));
        mistakes.dedup_by(|a, b| a.0 == b.0 && a.1 == b.1);
        return Err(mistakes);
    }

    let mut document = if creating {
        Document::read(b"")
    } else {
        Document::read(old)
    };
    let mut changed = Vec::new();

    for (field, kind, tag) in [
        ("display_name", TagKind::Course, "COURSE"),
        ("translit_title", TagKind::CourseTranslit, "COURSETRANSLIT"),
        ("scripter", TagKind::Scripter, "SCRIPTER"),
        ("description", TagKind::Description, "DESCRIPTION"),
    ] {
        if !has(field) {
            continue;
        }
        let new = match field {
            "display_name" => course.display_name.as_deref(),
            "translit_title" => course.translit_title.as_deref(),
            "scripter" => course.scripter.as_deref(),
            "description" => course.description.as_deref(),
            _ => None,
        };
        let old_value = match field {
            "display_name" => old_course.display_name.as_deref(),
            "translit_title" => old_course.translit_title.as_deref(),
            "scripter" => old_course.scripter.as_deref(),
            "description" => old_course.description.as_deref(),
            _ => None,
        };
        if new.is_some() && old_value == new && !document.tags(kind).is_empty() {
            continue;
        }
        let did = set_scalar(&mut document, kind, tag, new);
        if did {
            changed.push(field.to_owned());
        }
    }

    if has("levels") {
        let target = target_levels(&course.levels);
        let old_levels = old_course
            .levels
            .iter()
            .filter_map(|level| {
                let difficulty = level.difficulty.and_then(|value| value.as_known())?;
                Some((difficulty, level.level?))
            })
            .collect::<Vec<_>>();
        if ((target.is_empty() && !document.tags(TagKind::Meter).is_empty())
            || (!target.is_empty() && target != old_levels))
            && set_levels(&mut document, &target)
        {
            changed.push("levels".to_owned());
        }
    }

    if has("life_count") && set_life(&mut document, course.life_count) {
        changed.push("life_count".to_owned());
    }
    if has("endless") && set_endless(&mut document, course.endless.unwrap_or(false)) {
        changed.push("endless".to_owned());
    }

    if has("entries") {
        let same = !creating
            && course.entries.len() == old_entries.len()
            && course
                .entries
                .iter()
                .zip(&old_entries)
                .all(|(new, old)| entry_matches(new, old, songs) && writable_equal(new, old));
        if !same && apply_entries(&mut document, &course.entries, &picked, songs) {
            changed.push("entries".to_owned());
        }
    }

    Ok((document.bytes, changed))
}

fn validate(
    course: &Course,
    fields: &[String],
    picked: &[Option<usize>],
    old_entries: &[Entry],
    songs: &Songs,
) -> Vec<FieldMistake> {
    let has = |name: &str| fields.iter().any(|field| field == name);
    let mut mistakes = Vec::new();

    if has("display_name") {
        match course.display_name.as_deref() {
            None => mistakes.push((
                "display_name".to_owned(),
                "A course must have a `display_name`.".to_owned(),
            )),
            Some(value) => {
                if let Err(why) = check_text(value) {
                    mistakes.push(("display_name".to_owned(), why));
                }
            }
        }
    }
    for (field, value) in [
        ("translit_title", course.translit_title.as_deref()),
        ("scripter", course.scripter.as_deref()),
        ("description", course.description.as_deref()),
    ] {
        if has(field)
            && let Some(value) = value
            && let Err(why) = check_text(value)
        {
            mistakes.push((field.to_owned(), why));
        }
    }

    if has("levels") {
        let mut seen = [false; 7];
        for (i, level) in course.levels.iter().enumerate() {
            let difficulty = level
                .difficulty
                .and_then(|value| value.as_known())
                .filter(|difficulty| *difficulty != Difficulty::DIFFICULTY_UNSPECIFIED);
            match difficulty {
                None => mistakes.push((
                    format!("levels[{i}].difficulty"),
                    "A level must name its slot.".to_owned(),
                )),
                Some(difficulty) => {
                    let slot = difficulty as usize;
                    if seen.get(slot).copied().unwrap_or(false) {
                        mistakes.push((
                            format!("levels[{i}].difficulty"),
                            format!("`{}` is set more than once.", difficulty_label(difficulty)),
                        ));
                    } else if let Some(seen) = seen.get_mut(slot) {
                        *seen = true;
                    }
                }
            }
            match level.level {
                None => mistakes.push((
                    format!("levels[{i}].level"),
                    "A level must give its level.".to_owned(),
                )),
                Some(level) if level < 0 => mistakes.push((
                    format!("levels[{i}].level"),
                    "The level must be 0 or more.".to_owned(),
                )),
                Some(_) => {}
            }
        }
    }

    if has("life_count")
        && let Some(lives) = course.life_count
        && lives < 1
    {
        mistakes.push((
            "life_count".to_owned(),
            "The number of lives must be 1 or more. Leave it out for the life bar.".to_owned(),
        ));
    }

    if has("entries") {
        if course.entries.len() > MAX_ENTRIES {
            mistakes.push((
                "entries".to_owned(),
                format!("A course can have at most {MAX_ENTRIES} entries."),
            ));
        }
        for (i, entry) in course.entries.iter().enumerate() {
            let old_entry = picked[i].map(|at| &old_entries[at]);
            validate_entry(i, entry, old_entry, songs, &mut mistakes);
        }
    }

    mistakes
}

fn validate_entry(
    i: usize,
    entry: &Entry,
    matched: Option<&Entry>,
    songs: &Songs,
    mistakes: &mut Vec<FieldMistake>,
) {
    let at = format!("entries[{i}]");
    let reused = matched.is_some_and(|old| writable_equal(entry, old));
    let parts = validate_pick(&at, entry, matched, reused, songs, mistakes);
    validate_chart(&at, entry, matched, parts, mistakes);
    validate_gains(&at, entry, parts, mistakes);
    if let Some(modifiers) = entry.modifiers.as_deref()
        && !reused
        && let Err(why) = check_modifiers(modifiers)
    {
        mistakes.push((format!("{at}.modifiers"), why));
    }
}

fn validate_pick(
    at: &str,
    entry: &Entry,
    matched: Option<&Entry>,
    reused: bool,
    songs: &Songs,
    mistakes: &mut Vec<FieldMistake>,
) -> bool {
    match entry.pick.as_ref() {
        None => {
            mistakes.push((
                at.to_owned(),
                "An entry must have a `song` or a `rule`.".to_owned(),
            ));
        }
        Some(Pick::Song(song)) => {
            if !songs.contains_key(song) {
                mistakes.push((
                    format!("{at}.song"),
                    "There is no such song. Find one with ListSongs.".to_owned(),
                ));
            }
        }
        Some(Pick::Rule(rule)) => {
            let text = rule.trim();
            if !reused && let Err(why) = check_rule_safety(text) {
                mistakes.push((format!("{at}.rule"), why));
            }
            if let Err(why) = check_rule(text) {
                let old_rule = matched
                    .is_some_and(|old| matches!(&old.pick, Some(Pick::Rule(old)) if old == rule));
                if !old_rule {
                    mistakes.push((format!("{at}.rule"), why));
                }
            }
            return rule_has_parts(text);
        }
        Some(Pick::UnresolvedSong(song)) => {
            let old_song = matched.is_some_and(
                |old| matches!(&old.pick, Some(Pick::UnresolvedSong(old)) if old == song),
            );
            if !old_song {
                mistakes.push((
                    format!("{at}.unresolved_song"),
                    "A new entry must name a `song` or a `rule`. An unresolved song can only stay in an entry that is already in the file.".to_owned(),
                ));
            }
        }
    }
    false
}

fn validate_chart(
    at: &str,
    entry: &Entry,
    matched: Option<&Entry>,
    parts: bool,
    mistakes: &mut Vec<FieldMistake>,
) {
    let has_difficulty = entry.difficulty.is_some();
    let has_min = entry.min_level.is_some();
    let has_max = entry.max_level.is_some();
    let old_no_chart = matched.is_some_and(|old| {
        old.difficulty.is_none() && old.min_level.is_none() && old.max_level.is_none()
    });
    if parts {
        for (set, field) in [
            (has_difficulty, "difficulty"),
            (has_min, "min_level"),
            (has_max, "max_level"),
        ] {
            if set {
                mistakes.push((
                    format!("{at}.{field}"),
                    format!(
                        "A rule of parts says which chart with `DIFFICULTY` and `METER`, so do not set `{field}`."
                    ),
                ));
            }
        }
    } else if !has_difficulty && !has_min && !has_max {
        if !old_no_chart {
            mistakes.push((
                format!("{at}.difficulty"),
                "An entry must have a `difficulty`, or a `min_level` and `max_level`. Only a rule of parts has neither.".to_owned(),
            ));
        }
    } else if has_difficulty && (has_min || has_max) {
        mistakes.push((
            format!("{at}.difficulty"),
            "Set either `difficulty`, or `min_level` and `max_level`, not both.".to_owned(),
        ));
    } else if has_min != has_max {
        mistakes.push((
            at.to_owned(),
            "Set both `min_level` and `max_level`.".to_owned(),
        ));
    } else if let (Some(low), Some(high)) = (entry.min_level, entry.max_level)
        && low > high
    {
        mistakes.push((
            format!("{at}.max_level"),
            "`max_level` must not be lower than `min_level`.".to_owned(),
        ));
    }
}

fn validate_gains(at: &str, entry: &Entry, parts: bool, mistakes: &mut Vec<FieldMistake>) {
    if parts {
        if let Some(lives) = entry.gain_life_count
            && lives < 0
        {
            mistakes.push((
                format!("{at}.gain_life_count"),
                "The number of lives must be 0 or more.".to_owned(),
            ));
        }
        if let Some(seconds) = entry.gain_seconds {
            if !seconds.is_finite() || seconds < 0.0 {
                mistakes.push((
                    format!("{at}.gain_seconds"),
                    "The seconds must be a finite number of 0 or more.".to_owned(),
                ));
            } else if seconds.fract() != 0.0 || seconds > f64::from(i32::MAX) {
                mistakes.push((
                    format!("{at}.gain_seconds"),
                    "It must be a whole number of seconds, because DeadSync reads it as an integer.".to_owned(),
                ));
            }
        }
    } else {
        for (set, field) in [
            (entry.gain_life_count.is_some(), "gain_life_count"),
            (entry.gain_seconds.is_some(), "gain_seconds"),
        ] {
            if set {
                mistakes.push((
                    format!("{at}.{field}"),
                    "Gains are only for a rule of parts.".to_owned(),
                ));
            }
        }
    }
}

fn check_text(value: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        return Err("It must not be empty.".to_owned());
    }
    if value.contains(['\r', '\n']) {
        return Err("It must be one line.".to_owned());
    }
    if value.contains(';') {
        return Err("It must not have `;`, because a course tag ends there.".to_owned());
    }
    if value.contains("//") {
        return Err(
            "It must not have `//`, because that starts a comment in a course file.".to_owned(),
        );
    }
    if odd_trailing_backslashes(value) {
        return Err(
            "It must not end with an odd number of `\\`, because the tag would not end.".to_owned(),
        );
    }
    Ok(())
}

fn check_modifiers(value: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        return Err("It must not be empty.".to_owned());
    }
    if value.contains(['\r', '\n']) {
        return Err("It must be one line.".to_owned());
    }
    if value.contains(';') || value.contains("//") || value.contains(':') {
        return Err(
            "It must not have `;`, `//` or `:`, because the file uses them to separate values."
                .to_owned(),
        );
    }
    if odd_trailing_backslashes(value) {
        return Err("It must not end with an odd number of `\\`, because the file uses it to escape the next character.".to_owned());
    }
    Ok(())
}

fn check_rule_safety(value: &str) -> Result<(), String> {
    if value.contains(['\r', '\n']) {
        return Err("It must be one line.".to_owned());
    }
    if value.contains("//") {
        return Err(
            "It must not have `//`, because that starts a comment in a course file.".to_owned(),
        );
    }
    if has_unescaped_semicolon(value) {
        return Err(
            "Write `\\;` for `;`, because a course tag ends at an unescaped `;`.".to_owned(),
        );
    }
    if odd_trailing_backslashes(value) {
        return Err("It must not end with an odd number of `\\`, because it would escape the next character.".to_owned());
    }
    Ok(())
}

fn odd_trailing_backslashes(value: &str) -> bool {
    value
        .as_bytes()
        .iter()
        .rev()
        .take_while(|&&byte| byte == b'\\')
        .count()
        % 2
        == 1
}

fn has_unescaped_semicolon(value: &str) -> bool {
    let mut backslashes = 0;
    for &byte in value.as_bytes() {
        if byte == b'\\' {
            backslashes += 1;
            continue;
        }
        if byte == b';' && backslashes % 2 == 0 {
            return true;
        }
        backslashes = 0;
    }
    false
}

/// Checks the text of a rule against the grammar in `course.proto`.
fn check_rule(rule: &str) -> Result<(), String> {
    check_rule_safety(rule)?;
    let text = rule.trim();
    if text.is_empty() {
        return Err("A rule must not be empty.".to_owned());
    }
    if is_short_rule(text) {
        return Ok(());
    }
    let params = split_unescaped(text.as_bytes(), b':', usize::MAX);
    if params.is_empty() || text.is_empty() {
        return Err(
            "A rule must have parts, such as `GROUP=Pack`. Write them with `:` between them."
                .to_owned(),
        );
    }
    for param in params {
        if param.is_empty() {
            return Err("Each part must be `NAME=value`, with `:` between parts.".to_owned());
        }
        let pair = split_unescaped(param, b'=', usize::MAX);
        if pair.len() != 2 {
            return Err("Each part must be `NAME=value`.".to_owned());
        }
        let name = std::str::from_utf8(pair[0])
            .map_err(|error| format!("The name of a part must be text: {error}."))?
            .trim();
        let value = std::str::from_utf8(pair[1])
            .map_err(|error| format!("The value of a part must be text: {error}."))?;
        let value = value.trim();
        if name.eq_ignore_ascii_case("TITLE")
            || name.eq_ignore_ascii_case("GROUP")
            || name.eq_ignore_ascii_case("ARTIST")
            || name.eq_ignore_ascii_case("GENRE")
        {
            check_list(value, name, |item| !item.is_empty())?;
        } else if name.eq_ignore_ascii_case("DIFFICULTY") {
            check_list(value, name, |item| rule_difficulty(item).is_some())?;
        } else if name.eq_ignore_ascii_case("METER")
            || name.eq_ignore_ascii_case("BPMRANGE")
            || name.eq_ignore_ascii_case("DURATION")
        {
            check_range(name, value)?;
        } else if name.eq_ignore_ascii_case("SORT") {
            check_sort(value)?;
        } else {
            return Err(format!(
                "There is no part `{name}`. Use TITLE, GROUP, ARTIST, GENRE, DIFFICULTY, METER, BPMRANGE, DURATION or SORT."
            ));
        }
    }
    Ok(())
}

fn check_list(value: &str, name: &str, check_item: impl Fn(&str) -> bool) -> Result<(), String> {
    if value.trim().is_empty() {
        return Err(format!("`{name}` needs a value."));
    }
    for item in split_unescaped(value.as_bytes(), b',', usize::MAX) {
        let item = std::str::from_utf8(item)
            .map_err(|error| format!("The value of `{name}` must be text: {error}."))?
            .trim();
        if item.is_empty() {
            return Err(format!("`{name}` has an empty value."));
        }
        if !check_item(item) {
            return Err(format!("`{name}` does not have `{item}`."));
        }
    }
    Ok(())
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

fn check_sort(value: &str) -> Result<(), String> {
    let parts = split_unescaped(value.as_bytes(), b',', usize::MAX);
    let [order, place] = parts.as_slice() else {
        return Err("`SORT` must be `<order>,<place>`, such as `SORT=MostPlays,3`.".to_owned());
    };
    let order = std::str::from_utf8(order)
        .map_err(|error| format!("The order must be text: {error}."))?
        .trim();
    let known = ["MostPlays", "FewestPlays", "TopGrades", "LowestGrades"];
    if !known.iter().any(|name| order.eq_ignore_ascii_case(name)) {
        return Err(format!(
            "`SORT` must be MostPlays, FewestPlays, TopGrades or LowestGrades, not `{order}`."
        ));
    }
    let place = std::str::from_utf8(place)
        .map_err(|error| format!("The place must be a number: {error}."))?
        .trim();
    let place = place
        .parse::<i32>()
        .map_err(|error| format!("The place of `SORT` must be a whole number: {error}."))?;
    if place < 1 {
        return Err("The place of `SORT` must be 1 or more.".to_owned());
    }
    Ok(())
}

fn rule_difficulty(value: &str) -> Option<Difficulty> {
    let value = value.trim();
    if value.eq_ignore_ascii_case("beginner") {
        Some(Difficulty::BEGINNER)
    } else if ["easy", "basic", "light"]
        .iter()
        .any(|name| value.eq_ignore_ascii_case(name))
    {
        Some(Difficulty::EASY)
    } else if ["regular", "medium", "another", "trick", "standard"]
        .iter()
        .any(|name| value.eq_ignore_ascii_case(name))
    {
        Some(Difficulty::MEDIUM)
    } else if ["difficult", "hard", "ssr", "maniac", "heavy"]
        .iter()
        .any(|name| value.eq_ignore_ascii_case(name))
    {
        Some(Difficulty::HARD)
    } else if ["challenge", "expert", "oni", "smaniac"]
        .iter()
        .any(|name| value.eq_ignore_ascii_case(name))
    {
        Some(Difficulty::CHALLENGE)
    } else if value.eq_ignore_ascii_case("edit") {
        Some(Difficulty::EDIT)
    } else {
        None
    }
}

fn is_short_rule(rule: &str) -> bool {
    rule == "*" || is_random_group(rule) || sort_pick_ok(rule)
}

fn sort_pick_ok(rule: &str) -> bool {
    let rest = [
        rule.strip_prefix("GRADEBEST"),
        rule.strip_prefix("GRADEWORST"),
        rule.strip_prefix("BEST"),
        rule.strip_prefix("WORST"),
    ]
    .into_iter()
    .flatten()
    .next();
    rest.is_some_and(|rest| {
        !rest.is_empty()
            && rest.bytes().all(|byte| byte.is_ascii_digit())
            && rest.parse::<i32>().is_ok_and(|place| place > 0)
    })
}

fn rule_has_parts(rule: &str) -> bool {
    !is_short_rule(rule.trim())
}

fn difficulty_label(difficulty: Difficulty) -> &'static str {
    match difficulty {
        Difficulty::BEGINNER => "Beginner",
        Difficulty::EASY => "Easy",
        Difficulty::MEDIUM => "Medium",
        Difficulty::HARD => "Hard",
        Difficulty::CHALLENGE => "Challenge",
        Difficulty::EDIT => "Edit",
        Difficulty::DIFFICULTY_UNSPECIFIED => "",
    }
}

fn target_levels(levels: &[Level]) -> Vec<(Difficulty, i32)> {
    let mut result = levels
        .iter()
        .filter_map(|level| {
            let difficulty = level.difficulty.and_then(|value| value.as_known())?;
            let level = level.level?;
            Some((difficulty, level))
        })
        .collect::<Vec<_>>();
    result.sort_by_key(|(difficulty, _)| *difficulty as i32);
    result
}

fn insert_tag_line(document: &mut Document, tag: &str) {
    let pos = insertion_before_entries(document);
    let eol = document.line_ending.as_bytes();
    let mut text = Vec::new();
    if pos == document.bytes.len() && !document.bytes.is_empty() && !document.bytes.ends_with(b"\n")
    {
        text.extend_from_slice(eol);
    }
    text.extend_from_slice(tag.as_bytes());
    text.extend_from_slice(eol);
    document.apply(vec![Edit {
        start: pos,
        end: pos,
        text,
    }]);
}

fn insertion_before_entries(document: &Document) -> usize {
    let slots = slots(document);
    if let Some(slot) = slots.first() {
        let at = slot
            .mods
            .first()
            .map_or(slot.tag.start, |tag| tag.start.min(slot.tag.start));
        return line_start(&document.bytes, at);
    }
    document.bytes.len()
}

fn set_scalar(document: &mut Document, kind: TagKind, tag_name: &str, value: Option<&str>) -> bool {
    let tags = document.tags(kind);
    match value {
        Some(value) => {
            if tags.is_empty() {
                insert_tag_line(document, &format!("#{tag_name}:{value};"));
                true
            } else {
                let edits = tags
                    .iter()
                    .map(|tag| Edit {
                        start: tag.value_start,
                        end: tag.value_end,
                        text: value.as_bytes().to_vec(),
                    })
                    .collect();
                document.apply(edits);
                true
            }
        }
        None => {
            if tags.is_empty() {
                false
            } else {
                let edits = tags
                    .iter()
                    .map(|tag| line_removal(&document.bytes, tag))
                    .collect();
                document.apply(edits);
                true
            }
        }
    }
}

fn set_levels(document: &mut Document, levels: &[(Difficulty, i32)]) -> bool {
    let old_tags = document.tags(TagKind::Meter);
    if levels.is_empty() && old_tags.is_empty() {
        return false;
    }
    let eol = document.line_ending;
    let mut insert = Vec::new();
    if !levels.is_empty() {
        let lines = levels
            .iter()
            .map(|(difficulty, level)| format!("#METER:{}:{level};", difficulty_label(*difficulty)))
            .collect::<Vec<_>>();
        insert.extend_from_slice(lines.join(eol).as_bytes());
        insert.extend_from_slice(eol.as_bytes());
    }
    if old_tags.is_empty() {
        let pos = insertion_before_entries(document);
        if pos == document.bytes.len()
            && !document.bytes.is_empty()
            && !document.bytes.ends_with(b"\n")
        {
            let mut with_leading = eol.as_bytes().to_vec();
            with_leading.extend_from_slice(&insert);
            insert = with_leading;
        }
        document.apply(vec![Edit {
            start: pos,
            end: pos,
            text: insert,
        }]);
        return true;
    }
    let pos = line_start(&document.bytes, old_tags[0].start);
    let edits = old_tags
        .iter()
        .map(|tag| line_removal(&document.bytes, tag))
        .collect();
    document.apply(edits);
    if !insert.is_empty() {
        let pos = pos.min(document.bytes.len());
        document.apply(vec![Edit {
            start: pos,
            end: pos,
            text: insert,
        }]);
    }
    true
}

fn set_life(document: &mut Document, value: Option<i32>) -> bool {
    let tags = document.tags(TagKind::Lives);
    match value {
        Some(lives) => {
            let old = parse_document(document)
                .ok()
                .and_then(|parsed| parsed.course.life_count);
            if old == Some(lives) && !tags.is_empty() {
                return false;
            }
            if tags.is_empty() {
                insert_tag_line(document, &format!("#LIVES:{lives};"));
            } else {
                let edits = tags
                    .iter()
                    .map(|tag| Edit {
                        start: tag.value_start,
                        end: tag.value_end,
                        text: lives.to_string().into_bytes(),
                    })
                    .collect();
                document.apply(edits);
            }
            true
        }
        None => {
            if tags.is_empty() {
                false
            } else {
                let edits = tags
                    .iter()
                    .map(|tag| line_removal(&document.bytes, tag))
                    .collect();
                document.apply(edits);
                true
            }
        }
    }
}

fn set_endless(document: &mut Document, value: bool) -> bool {
    let tags = document.tags(TagKind::Repeat);
    if value {
        let old = parse_document(document)
            .ok()
            .and_then(|parsed| parsed.course.endless)
            .unwrap_or(false);
        if old && !tags.is_empty() {
            return false;
        }
        if tags.is_empty() {
            insert_tag_line(document, "#REPEAT:YES;");
        } else {
            let edits = tags
                .iter()
                .map(|tag| Edit {
                    start: tag.value_start,
                    end: tag.value_end,
                    text: b"YES".to_vec(),
                })
                .collect();
            document.apply(edits);
        }
        true
    } else if tags.is_empty() {
        false
    } else {
        let edits = tags
            .iter()
            .map(|tag| line_removal(&document.bytes, tag))
            .collect();
        document.apply(edits);
        true
    }
}

#[derive(Clone)]
struct Slot {
    tag: Tag,
    mods: Vec<Tag>,
    entry: Option<Entry>,
}

fn slots(document: &Document) -> Vec<Slot> {
    let mut result = Vec::new();
    let mut pending = Vec::new();
    for tag in &document.tags {
        if tag.kind == TagKind::Mods {
            pending.push(tag.clone());
            continue;
        }
        if tag.kind == TagKind::Song {
            let entry = parse_song_entry(trim(&tag.value));
            result.push(Slot {
                tag: tag.clone(),
                mods: std::mem::take(&mut pending),
                entry: Some(entry),
            });
        } else if tag.kind == TagKind::SongSelect {
            let entry = parse_song_select(trim(&tag.value));
            result.push(Slot {
                tag: tag.clone(),
                mods: std::mem::take(&mut pending),
                entry,
            });
        }
    }
    result
}

fn match_entries(requested: &[Entry], old: &[Entry], songs: &Songs) -> Vec<Option<usize>> {
    let mut used = vec![false; old.len()];
    let mut matches = Vec::with_capacity(requested.len());
    for entry in requested {
        let found = entry.pick.as_ref().and_then(|pick| {
            old.iter().enumerate().find(|(i, old)| {
                !used[*i]
                    && old
                        .pick
                        .as_ref()
                        .is_some_and(|old| pick_matches(pick, old, songs))
            })
        });
        match found {
            Some((i, _)) => {
                used[i] = true;
                matches.push(Some(i));
            }
            None => matches.push(None),
        }
    }
    matches
}

fn pick_matches(new: &Pick, old: &Pick, songs: &Songs) -> bool {
    match (new, old) {
        (Pick::Song(path), Pick::UnresolvedSong(text)) => {
            let Some((pack, song)) = songs.get(path) else {
                return false;
            };
            let Some((old_pack, old_song)) = song_folders(text) else {
                return false;
            };
            if !old_song.eq_ignore_ascii_case(song) {
                return false;
            }
            old_pack.is_none_or(|old_pack| old_pack.eq_ignore_ascii_case(pack))
        }
        (Pick::Rule(a), Pick::Rule(b))
        | (Pick::UnresolvedSong(a), Pick::UnresolvedSong(b))
        | (Pick::Song(a), Pick::Song(b)) => a == b,
        _ => false,
    }
}

fn entry_matches(new: &Entry, old: &Entry, songs: &Songs) -> bool {
    new.pick
        .as_ref()
        .zip(old.pick.as_ref())
        .is_some_and(|(new, old)| pick_matches(new, old, songs))
}

fn difficulty_key(entry: &Entry) -> Option<i32> {
    entry
        .difficulty
        .and_then(|value| value.as_known())
        .map(|difficulty| difficulty as i32)
}

fn writable_equal(new: &Entry, old: &Entry) -> bool {
    difficulty_key(new) == difficulty_key(old)
        && new.min_level == old.min_level
        && new.max_level == old.max_level
        && new.modifiers == old.modifiers
        && new.gain_life_count == old.gain_life_count
        && new.gain_seconds == old.gain_seconds
}

fn render_entry(entry: &Entry, songs: &Songs) -> String {
    let modifiers = entry.modifiers.as_deref().unwrap_or_default();
    match entry.pick.as_ref() {
        Some(Pick::Rule(rule)) if rule_has_parts(rule) => {
            let mut tag = format!("#SONGSELECT:{}", rule.trim());
            if !modifiers.is_empty() {
                tag.push_str(":MODS=");
                tag.push_str(modifiers);
            }
            if let Some(lives) = entry.gain_life_count {
                tag.push_str(":GAINLIVES=");
                tag.push_str(&lives.to_string());
            }
            if let Some(seconds) = entry.gain_seconds {
                tag.push_str(":GAINSECONDS=");
                tag.push_str(&seconds.to_string());
            }
            tag.push(';');
            tag
        }
        picked => {
            let pick_text = match picked {
                Some(Pick::Song(path)) => {
                    let (pack_folder, song_folder) = songs
                        .get(path)
                        .expect("the song was resolved before the file is written");
                    crate::playlist::song_line(pack_folder, song_folder)
                }
                Some(Pick::Rule(rule)) => rule.trim().to_owned(),
                Some(Pick::UnresolvedSong(text)) => text.clone(),
                None => String::new(),
            };
            let steps =
                if let Some(difficulty) = entry.difficulty.and_then(|value| value.as_known()) {
                    difficulty_label(difficulty).to_owned()
                } else {
                    match (entry.min_level, entry.max_level) {
                        (Some(low), Some(high)) if low == high => low.to_string(),
                        (Some(low), Some(high)) => format!("{low}..{high}"),
                        _ => String::new(),
                    }
                };
            format!("#SONG:{pick_text}:{steps}:{modifiers};")
        }
    }
}

fn apply_entries(
    document: &mut Document,
    requested: &[Entry],
    matches: &[Option<usize>],
    songs: &Songs,
) -> bool {
    let slots = slots(document);
    let valid_slots = slots
        .iter()
        .enumerate()
        .filter(|(_, slot)| slot.entry.is_some())
        .map(|(index, _)| index)
        .collect::<Vec<_>>();
    let eol = document.line_ending.as_bytes();
    let mut pieces = Vec::with_capacity(requested.len());
    for (i, entry) in requested.iter().enumerate() {
        let mut piece = Vec::new();
        if let Some(old_index) = matches.get(i).copied().flatten() {
            let slot_index = valid_slots[old_index];
            let slot = &slots[slot_index];
            for tag in &slot.mods {
                piece.extend_from_slice(&document.bytes[tag.start..tag.end]);
                piece.extend_from_slice(eol);
            }
            let old = slot.entry.as_ref().expect("the slot has an entry");
            if writable_equal(entry, old) {
                piece.extend_from_slice(&document.bytes[slot.tag.start..slot.tag.end]);
            } else {
                piece.extend_from_slice(render_entry(entry, songs).as_bytes());
            }
        } else {
            piece.extend_from_slice(render_entry(entry, songs).as_bytes());
        }
        pieces.push(piece);
    }

    let mut edits = Vec::new();
    for slot in &slots {
        for tag in &slot.mods {
            edits.push(line_removal(&document.bytes, tag));
        }
    }
    let old_count = slots.len();
    let new_count = pieces.len();
    for i in 0..old_count.min(new_count) {
        edits.push(Edit {
            start: slots[i].tag.start,
            end: slots[i].tag.end,
            text: pieces[i].clone(),
        });
    }
    for slot in &slots[new_count.min(old_count)..] {
        edits.push(line_removal(&document.bytes, &slot.tag));
    }
    if new_count > old_count {
        let extras = &pieces[old_count..];
        let mut text = Vec::new();
        let pos = if old_count == 0 {
            document.bytes.len()
        } else {
            line_end_after(&document.bytes, slots[old_count - 1].tag.end)
        };
        let at_end = pos == document.bytes.len();
        if at_end && !document.bytes.is_empty() && !document.bytes.ends_with(b"\n") {
            text.extend_from_slice(eol);
        }
        for (i, piece) in extras.iter().enumerate() {
            if i > 0 {
                text.extend_from_slice(eol);
            }
            text.extend_from_slice(piece);
        }
        text.extend_from_slice(eol);
        edits.push(Edit {
            start: pos,
            end: pos,
            text,
        });
    }
    if edits.is_empty() {
        return false;
    }
    document.apply(edits);
    true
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

/// The end of a tag value, and how many bytes were looked at. A `\;` does not end it.
fn terminator(bytes: &[u8], start: usize) -> (usize, usize) {
    let mut at = start;
    while at < bytes.len() {
        if bytes[at] == b'\\' {
            at += 2;
        } else if bytes[at] == b';' {
            return (at, at + 1 - start);
        } else {
            at += 1;
        }
    }
    (bytes.len(), bytes.len() - start)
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
    if song == "*" || is_sort_pick(song) || is_random_group(song) {
        return Pick::Rule(song.to_owned());
    }
    Pick::UnresolvedSong(song.to_owned())
}

fn is_sort_pick(song: &str) -> bool {
    let rest = [
        song.strip_prefix("GRADEBEST"),
        song.strip_prefix("GRADEWORST"),
        song.strip_prefix("BEST"),
        song.strip_prefix("WORST"),
    ]
    .into_iter()
    .flatten()
    .next();
    rest.is_some_and(|rest| rest.trim().parse::<i32>().is_ok())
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

fn meter_difficulty(text: &str) -> Option<Difficulty> {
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
        let Some(difficulty) = meter_difficulty(&difficulty) else {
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
            let seconds = arg.trim().parse::<i32>().unwrap_or(0).max(0);
            entry.gain_seconds = Some(f64::from(seconds));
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
                range_ok(arg)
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

fn range_ok(value: &str) -> bool {
    let value = value.trim();
    let mut parts = value.split('-');
    let Some(first) = parts
        .next()
        .and_then(|part| part.trim().parse::<f64>().ok())
    else {
        return false;
    };
    let last = match parts.next() {
        Some(part) => match part.trim().parse::<f64>() {
            Ok(last) => last,
            Err(_) => return false,
        },
        None => first,
    };
    parts.next().is_none() && first <= last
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
            #SONGSELECT:TITLE=thank u\\, next\\: live:GROUP=Pack:METER=7-9:SORT=FewestPlays,2:MODS=2x:GAINLIVES=2:GAINSECONDS=15;\r\n\
            // #COURSE:Comment;\r\n// #SONG:Pack\\Gone:Hard:;\r\n";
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
        assert_eq!(course.entries[3].gain_seconds, Some(15.0));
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

    #[test]
    fn the_rule_grammar_is_checked() {
        for good in [
            "*",
            "In The Groove/*",
            "BEST3",
            "GRADEWORST2",
            "TITLE=thank u\\, next:GROUP=Pack:METER=7-9:SORT=FewestPlays,2",
            "DIFFICULTY=Medium,Hard",
        ] {
            assert_eq!(check_rule(good), Ok(()), "{good}");
        }
        for bad in [
            "",
            "Pack/Song",
            "TITLE=",
            "LEVEL=9",
            "DIFFICULTY=Hrd",
            "METER=9-8",
            "SORT=MostPlays",
            "SORT=MostPlays,0",
            "TITLE=a;b",
            "TITLE=a//b",
        ] {
            assert!(check_rule(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn an_update_keeps_the_bytes_it_does_not_change() {
        let old = b"#COURSE:Old;\r\n// keep\r\n#UNKNOWN:\xff;\r\n#MODS:TIME=0:MODS=2x;\r\n\
            #SONG:Pack/One:Hard:1.5x;\r\n#MODS:TIME=5:MODS=reverse;\r\n#SONG:Pack/Two:Easy:;\r\n";
        let mut course = parse(old).unwrap().course;
        course.display_name = Some("New".to_owned());
        let (bytes, changed) =
            update(old, &course, &["display_name".to_owned()], &HashMap::new()).unwrap();
        assert_eq!(changed, ["display_name"]);
        assert_eq!(
            bytes,
            b"#COURSE:New;\r\n// keep\r\n#UNKNOWN:\xff;\r\n#MODS:TIME=0:MODS=2x;\r\n\
              #SONG:Pack/One:Hard:1.5x;\r\n#MODS:TIME=5:MODS=reverse;\r\n#SONG:Pack/Two:Easy:;\r\n"
        );
    }
}
