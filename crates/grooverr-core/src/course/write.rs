//! Changes a course file without losing the bytes that the change does not touch.

use std::collections::HashMap;

use grooverr_proto::v1::{
    Course, Difficulty,
    course::{Entry, Level, entry::Pick},
};

use super::{
    Document, Tag, TagKind, check_range, course_difficulty, is_random_group, parse_document,
    parse_song_entry, parse_song_select, song_folders, sort_pick_place, split_unescaped, trim,
};

/// The folders of a song: pack and song.
type Folders = (String, String);

/// The folders of the songs that an update names, by API path.
type Songs = HashMap<String, Folders>;

/// One field that is wrong, and what is wrong.
type FieldMistake = (String, String);

/// What an update wrote, and the fields that changed.
type Changes = (Vec<u8>, Vec<String>);

impl Document {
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
    let mut document = Document::read(old);
    let old_course = if creating {
        Course::default()
    } else {
        parse_document(&document)
            .map_err(|reason| vec![(String::new(), reason)])?
            .course
    };
    let has = |name: &str| fields.iter().any(|field| field == name);
    let old_entries = old_course.entries.clone();
    let picked = match_entries(&course.entries, &old_entries, songs);

    let mut mistakes = validate(course, fields, &picked, &old_entries);
    if !mistakes.is_empty() {
        mistakes.sort_by(|a, b| a.0.cmp(&b.0));
        mistakes.dedup_by(|a, b| a.0 == b.0 && a.1 == b.1);
        return Err(mistakes);
    }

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
        if set_scalar(&mut document, kind, tag, new) {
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

    update_controls(&mut document, course, &old_course, fields, &mut changed);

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

fn update_controls(
    document: &mut Document,
    course: &Course,
    old_course: &Course,
    fields: &[String],
    changed: &mut Vec<String>,
) {
    let has = |name: &str| fields.iter().any(|field| field == name);
    if has("life_count")
        && !(course.life_count.is_some()
            && old_course.life_count == course.life_count
            && !document.tags(TagKind::Lives).is_empty())
    {
        let value = course.life_count.map(|lives| lives.to_string());
        if set_scalar(document, TagKind::Lives, "LIVES", value.as_deref()) {
            changed.push("life_count".to_owned());
        }
    }
    if has("endless") {
        let endless = course.endless.unwrap_or(false);
        if !(endless
            && old_course.endless == Some(true)
            && !document.tags(TagKind::Repeat).is_empty())
            && set_scalar(
                document,
                TagKind::Repeat,
                "REPEAT",
                endless.then_some("YES"),
            )
        {
            changed.push("endless".to_owned());
        }
    }
}

fn validate(
    course: &Course,
    fields: &[String],
    picked: &[Option<usize>],
    old_entries: &[Entry],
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
            let Some(difficulty) = level.difficulty.and_then(|value| value.as_known()) else {
                continue;
            };
            if difficulty == Difficulty::DIFFICULTY_UNSPECIFIED {
                continue;
            }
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

    if has("entries") {
        for (i, entry) in course.entries.iter().enumerate() {
            let old_entry = picked[i].map(|at| &old_entries[at]);
            validate_entry(i, entry, old_entry, &mut mistakes);
        }
    }

    mistakes
}

fn validate_entry(
    i: usize,
    entry: &Entry,
    matched: Option<&Entry>,
    mistakes: &mut Vec<FieldMistake>,
) {
    let at = format!("entries[{i}]");
    let reused = matched.is_some_and(|old| writable_equal(entry, old));
    let parts = validate_pick(&at, entry, matched, mistakes);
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
    mistakes: &mut Vec<FieldMistake>,
) -> bool {
    match entry.pick.as_ref() {
        None | Some(Pick::Song(_)) => {}
        Some(Pick::Rule(rule)) => {
            let text = rule.trim();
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
    } else if !has_difficulty && !has_min && !has_max && !old_no_chart {
        mistakes.push((
            format!("{at}.difficulty"),
            "An entry must have a `difficulty`, or a `min_level` and `max_level`. Only a rule of parts has neither.".to_owned(),
        ));
    }
}

fn validate_gains(at: &str, entry: &Entry, parts: bool, mistakes: &mut Vec<FieldMistake>) {
    if parts {
        return;
    }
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

fn check_text(value: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        return Err("It must not be empty.".to_owned());
    }
    check_tag_text(value, false, &[])
}

fn check_modifiers(value: &str) -> Result<(), String> {
    if value.trim().is_empty() {
        return Err("It must not be empty.".to_owned());
    }
    check_tag_text(value, false, &[':'])
}

fn check_rule_safety(value: &str) -> Result<(), String> {
    check_tag_text(value, true, &[])
}

/// Checks the characters of text in a tag. `escapes` lets a backslash escape a `;`.
fn check_tag_text(value: &str, escapes: bool, extra: &[char]) -> Result<(), String> {
    let semicolon = if escapes {
        has_unescaped_semicolon(value)
    } else {
        value.contains(';')
    };
    if semicolon || extra.iter().any(|character| value.contains(*character)) {
        return Err(
            "It must not have `;` or a character that the file uses to separate values, unless escaped."
                .to_owned(),
        );
    }
    if odd_trailing_backslashes(value) {
        return Err("It must not end with an odd number of `\\`, because the file uses it to escape the next character.".to_owned());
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
            check_list(value, name, |item| course_difficulty(item).is_some())?;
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

fn is_short_rule(rule: &str) -> bool {
    rule == "*" || is_random_group(rule) || sort_pick_place(rule).is_some_and(|place| place > 0)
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
            let entry = parse_song_entry(trim(tag.value(document)));
            result.push(Slot {
                tag: tag.clone(),
                mods: std::mem::take(&mut pending),
                entry: Some(entry),
            });
        } else if tag.kind == TagKind::SongSelect {
            let entry = parse_song_select(trim(tag.value(document)));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rule_grammar_is_checked() {
        for good in [
            "*",
            "In The Groove/*",
            "BEST3",
            "GRADEWORST2",
            "TITLE=thank u\\, next:GROUP=Pack:METER=7-9:SORT=FewestPlays,2",
            "DIFFICULTY=Medium,Hard",
            "TITLE=thank u\\; next",
            "TITLE=a//b",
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
        ] {
            assert!(check_rule(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn an_update_keeps_the_bytes_it_does_not_change() {
        let old = b"#COURSE:Old;\r\n// keep\r\n#UNKNOWN:\xff;\r\n#MODS:TIME=0:MODS=2x;\r\n\
            #SONG:Pack/One:Hard:1.5x;\r\n#MODS:TIME=5:MODS=reverse;\r\n#SONG:Pack/Two:Easy:;\r\n";
        let mut course = parse_document(&Document::read(old)).unwrap().course;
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
