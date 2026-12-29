//! Changes a course file without losing the bytes that the change does not touch.

use std::{collections::HashMap, fmt::Write as _};

use grooverr_proto::v1::{
    Course, Difficulty,
    course::{Entry, Level, entry::Pick},
};

use super::{
    Document, Segment, Tag, TagKind, check_range, course_difficulty, is_random_group,
    parse_document, parse_song_entry, parse_song_select, song_folders, sort_pick_place,
    split_unescaped, trim,
};

/// The folders of a song: pack and song.
type Folders = (String, String);

/// The folders of the songs that an update names, by API path.
type Songs = HashMap<String, Folders>;

/// One field that is wrong, and what is wrong.
type FieldMistake = (String, String);

/// What an update wrote, and the fields that changed.
type Changes = (Vec<u8>, Vec<String>);

fn encode(document: &Document) -> Vec<u8> {
    let mut bytes = Vec::new();
    for segment in &document.segments {
        match segment {
            Segment::Raw(raw) => bytes.extend_from_slice(raw),
            Segment::Tag(tag) => {
                bytes.push(b'#');
                bytes.extend_from_slice(&tag.name);
                bytes.push(b':');
                bytes.extend_from_slice(&tag.value);
                if tag.closed {
                    bytes.push(b';');
                }
            }
        }
    }
    bytes
}

fn tag(name: &str, value: &str) -> Tag {
    Tag {
        name: name.into(),
        value: value.into(),
        closed: true,
    }
}

fn tag_segment(name: &str, value: &str) -> Segment {
    Segment::Tag(tag(name, value))
}

fn tag_indices(document: &Document, kind: TagKind) -> Vec<usize> {
    (0..document.segments.len())
        .filter(
            |&index| matches!(&document.segments[index], Segment::Tag(tag) if tag.kind() == kind),
        )
        .collect()
}

fn has_tag(document: &Document, kind: TagKind) -> bool {
    !tag_indices(document, kind).is_empty()
}

fn ends_with_newline(segments: &[Segment]) -> bool {
    match segments.last() {
        Some(Segment::Raw(bytes)) => bytes.ends_with(b"\n"),
        Some(Segment::Tag(Tag {
            closed: false,
            value,
            ..
        })) => value.ends_with(b"\n"),
        _ => false,
    }
}

fn start_of_line(segments: &[Segment], index: usize) -> usize {
    (0..index)
        .rev()
        .find(|&at| matches!(&segments[at], Segment::Raw(bytes) if bytes.ends_with(b"\n")))
        .map_or(0, |at| at + 1)
}

fn removal_range(segments: &[Segment], index: usize) -> (usize, usize) {
    let start = start_of_line(segments, index);
    let end = (start..segments.len())
        .find(|&at| matches!(&segments[at], Segment::Raw(bytes) if bytes.ends_with(b"\n")))
        .map_or(segments.len(), |at| at + 1);
    let alone = (start..end).all(|at| {
        at == index
            || matches!(&segments[at], Segment::Raw(bytes)
                if bytes.iter().all(|byte| matches!(byte, b' ' | b'\t' | b'\r' | b'\n')))
    });
    if alone {
        (start, end)
    } else {
        (index, index + 1)
    }
}

fn splice_edits(document: &mut Document, mut edits: Vec<(usize, usize, Vec<Segment>)>) {
    edits.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    for (start, end, new) in edits {
        document.segments.splice(start..end, new);
    }
}

fn removal_edit(segments: &[Segment], index: usize) -> (usize, usize, Vec<Segment>) {
    let (start, end) = removal_range(segments, index);
    (start, end, Vec::new())
}

fn remove_tags(document: &mut Document, indices: Vec<usize>) {
    let edits = indices
        .into_iter()
        .map(|index| removal_edit(&document.segments, index))
        .collect();
    splice_edits(document, edits);
}

fn insert_line(document: &mut Document, at: usize, mut block: Vec<Segment>) {
    if block.is_empty() {
        return;
    }
    if at == document.segments.len()
        && !document.segments.is_empty()
        && !ends_with_newline(&document.segments)
    {
        block.insert(0, Segment::Raw(document.line_ending.into()));
    }
    document.segments.splice(at..at, block);
}

fn scalar<'a>(course: &'a Course, field: &str) -> Option<&'a str> {
    match field {
        "display_name" => course.display_name.as_deref(),
        "translit_title" => course.translit_title.as_deref(),
        "scripter" => course.scripter.as_deref(),
        "description" => course.description.as_deref(),
        _ => None,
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
        let new = scalar(course, field);
        let old = scalar(&old_course, field);
        if new.is_some() && old == new && has_tag(&document, kind) {
            continue;
        }
        if set_scalar(&mut document, kind, tag, new) {
            changed.push(field.to_owned());
        }
    }

    if has("levels") {
        let target = target_levels(&course.levels);
        let old_levels = target_levels(&old_course.levels);
        if ((target.is_empty() && has_tag(&document, TagKind::Meter))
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

    Ok((encode(&document), changed))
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
            && has_tag(document, TagKind::Lives))
    {
        let value = course.life_count.map(|lives| lives.to_string());
        if set_scalar(document, TagKind::Lives, "LIVES", value.as_deref()) {
            changed.push("life_count".to_owned());
        }
    }
    if has("endless") {
        let endless = course.endless.unwrap_or(false);
        if !(endless && old_course.endless == Some(true) && has_tag(document, TagKind::Repeat))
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
            None => mistake(
                &mut mistakes,
                "display_name",
                "A course must have a `display_name`.",
            ),
            Some(value) => check_field(&mut mistakes, "display_name", value),
        }
    }
    for (field, value) in [
        ("translit_title", course.translit_title.as_deref()),
        ("scripter", course.scripter.as_deref()),
        ("description", course.description.as_deref()),
    ] {
        if has(field)
            && let Some(value) = value
        {
            check_field(&mut mistakes, field, value);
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
                mistake(
                    &mut mistakes,
                    format!("levels[{i}].difficulty"),
                    format!("`{}` is set more than once.", difficulty_label(difficulty)),
                );
            } else if let Some(seen) = seen.get_mut(slot) {
                *seen = true;
            }
        }
    }
    if has("entries") {
        for (i, entry) in course.entries.iter().enumerate() {
            let matched = picked[i].map(|at| &old_entries[at]);
            validate_entry(i, entry, matched, &mut mistakes);
        }
    }
    mistakes
}

fn mistake(mistakes: &mut Vec<FieldMistake>, field: impl Into<String>, reason: impl Into<String>) {
    mistakes.push((field.into(), reason.into()));
}

fn check_field(mistakes: &mut Vec<FieldMistake>, field: &str, value: &str) {
    if let Err(why) = check_text(value, &[]) {
        mistake(mistakes, field, why);
    }
}

fn validate_entry(
    i: usize,
    entry: &Entry,
    matched: Option<&Entry>,
    mistakes: &mut Vec<FieldMistake>,
) {
    let at = format!("entries[{i}]");
    let old_pick = matched.and_then(|old| old.pick.as_ref());
    let parts = match entry.pick.as_ref() {
        Some(Pick::Rule(rule)) => {
            let text = rule.trim();
            if let Err(why) = check_rule(text)
                && !matches!(old_pick, Some(Pick::Rule(old)) if old == rule)
            {
                mistake(mistakes, format!("{at}.rule"), why);
            }
            rule_has_parts(text)
        }
        Some(Pick::UnresolvedSong(song)) => {
            if !matches!(old_pick, Some(Pick::UnresolvedSong(old)) if old == song) {
                mistake(
                    mistakes,
                    format!("{at}.unresolved_song"),
                    "A new entry must name a `song` or a `rule`. An unresolved song can only stay in an entry that is already in the file.",
                );
            }
            false
        }
        None | Some(Pick::Song(_)) => false,
    };
    let chart = [
        (entry.difficulty.is_some(), "difficulty"),
        (entry.min_level.is_some(), "min_level"),
        (entry.max_level.is_some(), "max_level"),
    ];
    if parts {
        for (set, field) in chart {
            if set {
                mistake(
                    mistakes,
                    format!("{at}.{field}"),
                    format!(
                        "A rule of parts says which chart with `DIFFICULTY` and `METER`, so do not set `{field}`."
                    ),
                );
            }
        }
    } else {
        let old_no_chart = matched.is_some_and(|old| {
            old.difficulty.is_none() && old.min_level.is_none() && old.max_level.is_none()
        });
        if chart.iter().all(|(set, _)| !set) && !old_no_chart {
            mistake(
                mistakes,
                format!("{at}.difficulty"),
                "An entry must have a `difficulty`, or a `min_level` and `max_level`. Only a rule of parts has neither.",
            );
        }
        for (set, field) in [
            (entry.gain_life_count.is_some(), "gain_life_count"),
            (entry.gain_seconds.is_some(), "gain_seconds"),
        ] {
            if set {
                mistake(
                    mistakes,
                    format!("{at}.{field}"),
                    "Gains are only for a rule of parts.",
                );
            }
        }
    }
    if let Some(modifiers) = entry.modifiers.as_deref()
        && !matched.is_some_and(|old| writable_equal(entry, old))
        && let Err(why) = check_text(modifiers, &[':'])
    {
        mistake(mistakes, format!("{at}.modifiers"), why);
    }
}

fn check_text(value: &str, extra: &[char]) -> Result<(), String> {
    if value.trim().is_empty() {
        return Err("It must not be empty.".to_owned());
    }
    check_tag_text(value, false, extra)
}

fn utf8<'a>(bytes: &'a [u8], what: &str) -> Result<&'a str, String> {
    std::str::from_utf8(bytes).map_err(|error| format!("{what}: {error}."))
}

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
    let count = value
        .bytes()
        .rev()
        .take_while(|&byte| byte == b'\\')
        .count();
    count % 2 == 1
}

fn has_unescaped_semicolon(value: &str) -> bool {
    split_unescaped(value.as_bytes(), b';', usize::MAX).len() > 1
}

/// Checks the text of a rule against the grammar in `course.proto`.
fn check_rule(rule: &str) -> Result<(), String> {
    check_tag_text(rule, true, &[])?;
    let text = rule.trim();
    if text.is_empty() {
        return Err("A rule must not be empty.".to_owned());
    }
    if is_short_rule(text) {
        return Ok(());
    }
    for param in split_unescaped(text.as_bytes(), b':', usize::MAX) {
        if param.is_empty() {
            return Err("Each part must be `NAME=value`, with `:` between parts.".to_owned());
        }
        let pair = split_unescaped(param, b'=', usize::MAX);
        if pair.len() != 2 {
            return Err("Each part must be `NAME=value`.".to_owned());
        }
        let name = utf8(pair[0], "The name of a part must be text")?.trim();
        let value = utf8(pair[1], "The value of a part must be text")?.trim();
        let name_is = |names: &[&str]| names.iter().any(|known| name.eq_ignore_ascii_case(known));
        if name_is(&["TITLE", "GROUP", "ARTIST", "GENRE"]) {
            check_list(value, name, |item| !item.is_empty())?;
        } else if name.eq_ignore_ascii_case("DIFFICULTY") {
            check_list(value, name, |item| course_difficulty(item).is_some())?;
        } else if name_is(&["METER", "BPMRANGE", "DURATION"]) {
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
        let what = format!("The value of `{name}` must be text");
        let item = utf8(item, &what)?.trim();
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
    let order = utf8(order, "The order must be text")?.trim();
    let known = ["MostPlays", "FewestPlays", "TopGrades", "LowestGrades"];
    if !known.iter().any(|name| order.eq_ignore_ascii_case(name)) {
        return Err(format!(
            "`SORT` must be MostPlays, FewestPlays, TopGrades or LowestGrades, not `{order}`."
        ));
    }
    let place = utf8(place, "The place must be a number")?.trim();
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
            Some((difficulty, level.level?))
        })
        .collect::<Vec<_>>();
    result.sort_by_key(|(difficulty, _)| *difficulty as i32);
    result
}

fn insertion_before_entries(document: &Document) -> usize {
    let slots = slots(document);
    if let Some(slot) = slots.first() {
        let at = slot.mods.first().copied().unwrap_or(slot.tag);
        return start_of_line(&document.segments, at);
    }
    document.segments.len()
}

fn set_scalar(document: &mut Document, kind: TagKind, tag_name: &str, value: Option<&str>) -> bool {
    let indices = tag_indices(document, kind);
    let Some(value) = value else {
        if indices.is_empty() {
            return false;
        }
        remove_tags(document, indices);
        return true;
    };
    if indices.is_empty() {
        let at = insertion_before_entries(document);
        let eol = Segment::Raw(document.line_ending.into());
        insert_line(document, at, vec![tag_segment(tag_name, value), eol]);
    } else {
        for index in indices {
            if let Segment::Tag(tag) = &mut document.segments[index] {
                tag.value = value.into();
            }
        }
    }
    true
}

fn set_levels(document: &mut Document, levels: &[(Difficulty, i32)]) -> bool {
    let old_tags = tag_indices(document, TagKind::Meter);
    if levels.is_empty() && old_tags.is_empty() {
        return false;
    }
    let eol: Vec<u8> = document.line_ending.into();
    let mut block = Vec::new();
    for (i, (difficulty, level)) in levels.iter().enumerate() {
        if i > 0 {
            block.push(Segment::Raw(eol.clone()));
        }
        let value = format!("{}:{level}", difficulty_label(*difficulty));
        block.push(tag_segment("METER", &value));
    }
    if !block.is_empty() {
        block.push(Segment::Raw(eol));
    }
    if old_tags.is_empty() {
        let at = insertion_before_entries(document);
        insert_line(document, at, block);
        return true;
    }
    let at = start_of_line(&document.segments, old_tags[0]);
    remove_tags(document, old_tags);
    document.segments.splice(at..at, block);
    true
}

struct Slot {
    mods: Vec<usize>,
    tag: usize,
    entry: Option<Entry>,
}

fn slots(document: &Document) -> Vec<Slot> {
    let mut result = Vec::new();
    let mut pending = Vec::new();
    for (index, segment) in document.segments.iter().enumerate() {
        let Segment::Tag(tag) = segment else {
            continue;
        };
        let entry = match tag.kind() {
            TagKind::Mods => {
                pending.push(index);
                continue;
            }
            TagKind::Song => Some(parse_song_entry(trim(&tag.value))),
            TagKind::SongSelect => parse_song_select(trim(&tag.value)),
            _ => continue,
        };
        result.push(Slot {
            mods: std::mem::take(&mut pending),
            tag: index,
            entry,
        });
    }
    result
}

fn match_entries(requested: &[Entry], old: &[Entry], songs: &Songs) -> Vec<Option<usize>> {
    let mut used = vec![false; old.len()];
    requested
        .iter()
        .map(|entry| {
            let pick = entry.pick.as_ref()?;
            let found = old.iter().enumerate().position(|(i, old)| {
                !used[i]
                    && old
                        .pick
                        .as_ref()
                        .is_some_and(|old| pick_matches(pick, old, songs))
            })?;
            used[found] = true;
            Some(found)
        })
        .collect()
}

fn pick_matches(new: &Pick, old: &Pick, songs: &Songs) -> bool {
    match (new, old) {
        (Pick::Song(path), Pick::UnresolvedSong(text)) => {
            let (Some((pack, song)), Some((old_pack, old_song))) =
                (songs.get(path), song_folders(text))
            else {
                return false;
            };
            old_song.eq_ignore_ascii_case(song)
                && old_pack.is_none_or(|old_pack| old_pack.eq_ignore_ascii_case(pack))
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
    Some(entry.difficulty.and_then(|value| value.as_known())? as i32)
}

fn writable_equal(new: &Entry, old: &Entry) -> bool {
    difficulty_key(new) == difficulty_key(old)
        && new.min_level == old.min_level
        && new.max_level == old.max_level
        && new.modifiers == old.modifiers
        && new.gain_life_count == old.gain_life_count
        && new.gain_seconds == old.gain_seconds
}

fn render_entry(entry: &Entry, songs: &Songs) -> Tag {
    let modifiers = entry.modifiers.as_deref().unwrap_or_default();
    if let Some(Pick::Rule(rule)) = entry.pick.as_ref()
        && rule_has_parts(rule)
    {
        let mut value = rule.trim().to_owned();
        if !modifiers.is_empty() {
            let _ = write!(value, ":MODS={modifiers}");
        }
        if let Some(lives) = entry.gain_life_count {
            let _ = write!(value, ":GAINLIVES={lives}");
        }
        if let Some(seconds) = entry.gain_seconds {
            let _ = write!(value, ":GAINSECONDS={seconds}");
        }
        return tag("SONGSELECT", &value);
    }
    let pick_text = match entry.pick.as_ref() {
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
    let steps = if let Some(difficulty) = entry.difficulty.and_then(|value| value.as_known()) {
        difficulty_label(difficulty).to_owned()
    } else {
        match (entry.min_level, entry.max_level) {
            (Some(low), Some(high)) if low == high => low.to_string(),
            (Some(low), Some(high)) => format!("{low}..{high}"),
            _ => String::new(),
        }
    };
    tag("SONG", &format!("{pick_text}:{steps}:{modifiers}"))
}

fn line_end_after(segments: &[Segment], index: usize) -> usize {
    (index + 1..segments.len())
        .find(|&at| matches!(&segments[at], Segment::Raw(bytes) if bytes.ends_with(b"\n")))
        .map_or(segments.len(), |at| at + 1)
}

fn apply_entries(
    document: &mut Document,
    requested: &[Entry],
    matches: &[Option<usize>],
    songs: &Songs,
) -> bool {
    let old_slots = slots(document);
    let valid = old_slots
        .iter()
        .filter(|slot| slot.entry.is_some())
        .collect::<Vec<_>>();
    let eol = document.line_ending.as_bytes().to_vec();
    let mut pieces = Vec::with_capacity(requested.len());
    for (i, entry) in requested.iter().enumerate() {
        let mut piece = Vec::new();
        if let Some(old_index) = matches.get(i).copied().flatten() {
            let slot = valid[old_index];
            for &mod_index in &slot.mods {
                piece.push(document.segments[mod_index].clone());
                piece.push(Segment::Raw(eol.clone()));
            }
            let old = slot.entry.as_ref().expect("the slot has an entry");
            if writable_equal(entry, old) {
                piece.push(document.segments[slot.tag].clone());
            } else {
                piece.push(Segment::Tag(render_entry(entry, songs)));
            }
        } else {
            piece.push(Segment::Tag(render_entry(entry, songs)));
        }
        pieces.push(piece);
    }

    let old_count = old_slots.len();
    let new_count = pieces.len();
    let mut edits = Vec::new();
    for slot in &old_slots {
        for &mod_index in &slot.mods {
            edits.push(removal_edit(&document.segments, mod_index));
        }
    }
    for (i, slot) in old_slots.iter().enumerate() {
        if i < new_count {
            edits.push((slot.tag, slot.tag + 1, pieces[i].clone()));
        } else {
            edits.push(removal_edit(&document.segments, slot.tag));
        }
    }
    if new_count > old_count {
        let at = if old_count == 0 {
            document.segments.len()
        } else {
            line_end_after(&document.segments, old_slots[old_count - 1].tag)
        };
        let mut block = pieces[old_count..]
            .iter()
            .flat_map(|piece| {
                piece
                    .iter()
                    .cloned()
                    .chain(std::iter::once(Segment::Raw(eol.clone())))
            })
            .collect::<Vec<_>>();
        if at == document.segments.len()
            && !document.segments.is_empty()
            && !ends_with_newline(&document.segments)
        {
            block.insert(0, Segment::Raw(eol));
        }
        edits.push((at, at, block));
    }
    if edits.is_empty() {
        return false;
    }
    splice_edits(document, edits);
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
