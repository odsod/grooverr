//! The steps of a chart.

use std::{
    collections::{BTreeMap, btree_map::Entry},
    fmt::Write as _,
};

use crate::{DwiError, escape, tags::Tag};

/// 192 for a measure, so each step of the format is on a row.
pub(crate) const ROWS_PER_BEAT: u32 = 48;
const ROWS_PER_MEASURE: u32 = 192;
/// An eighth: how far a step goes without brackets.
const EIGHTH: u32 = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Single,
    Double,
    Couple,
    Solo,
}

impl Mode {
    pub(crate) fn from_tag(name: &str) -> Option<Self> {
        match name {
            "SINGLE" => Some(Self::Single),
            "DOUBLE" => Some(Self::Double),
            "COUPLE" => Some(Self::Couple),
            "SOLO" => Some(Self::Solo),
            _ => None,
        }
    }

    fn steps_type(self) -> &'static str {
        match self {
            Self::Single => "dance-single",
            Self::Double => "dance-double",
            Self::Couple => "dance-couple",
            Self::Solo => "dance-solo",
        }
    }

    fn pads(self) -> usize {
        match self {
            Self::Single | Self::Solo => 1,
            Self::Double | Self::Couple => 2,
        }
    }

    /// The arrows of one pad, in the order of an `.sm`.
    fn arrows(self) -> &'static [Arrow] {
        use Arrow::{Down, Left, Right, Up, UpLeft, UpRight};
        match self {
            Self::Solo => &[Left, UpLeft, Down, Up, UpRight, Right],
            _ => &[Left, Down, Up, Right],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Arrow {
    Left,
    UpLeft,
    Down,
    Up,
    UpRight,
    Right,
}

/// The arrows of a character. The digits are as on a keypad.
fn arrows(character: char) -> Option<&'static [Arrow]> {
    use Arrow::{Down, Left, Right, Up, UpLeft, UpRight};
    let arrows: &[Arrow] = match character {
        '0' | '5' => &[],
        '1' => &[Down, Left],
        '2' => &[Down],
        '3' => &[Down, Right],
        '4' => &[Left],
        '6' => &[Right],
        '7' => &[Up, Left],
        '8' => &[Up],
        '9' => &[Up, Right],
        'A' => &[Up, Down],
        'B' => &[Left, Right],
        'C' => &[UpLeft],
        'D' => &[UpRight],
        'E' => &[Left, UpLeft],
        'F' => &[UpLeft, Down],
        'G' => &[UpLeft, Up],
        'H' => &[UpLeft, Right],
        'I' => &[Left, UpRight],
        'J' => &[Down, UpRight],
        'K' => &[Up, UpRight],
        'L' => &[UpRight, Right],
        'M' => &[UpLeft, UpRight],
        _ => return None,
    };
    Some(arrows)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Note {
    Tap,
    /// The start of a hold, and later also its end.
    Hold,
    End,
}

#[derive(Debug)]
pub(crate) struct Chart {
    mode: Mode,
    difficulty: &'static str,
    /// The name of the difficulty, if an `.sm` has no such one.
    description: String,
    level: u32,
    /// By row and column.
    notes: BTreeMap<(u32, usize), Note>,
}

impl Chart {
    /// Nothing if it has no steps: some programs write each difficulty, also those that nobody made.
    pub(crate) fn read(mode: Mode, tag: &Tag) -> Result<Option<Self>, DwiError> {
        let name = tag.param(0);
        let mut notes = BTreeMap::new();
        for pad in 0..mode.pads() {
            read_pad(mode, pad, tag.param(2 + pad), &mut notes).map_err(|reason| {
                DwiError(format!("the chart `{} {name}` has {reason}", tag.name))
            })?;
        }
        let difficulty = difficulty(name);
        Ok((!notes.is_empty()).then(|| Self {
            mode,
            difficulty: difficulty.unwrap_or("Edit"),
            description: difficulty.map_or_else(|| escape(name), |_| String::new()),
            level: tag.param(1).parse().unwrap_or(1),
            notes,
        }))
    }

    pub(crate) fn write(&self, sm: &mut String) {
        let Self {
            difficulty,
            description,
            level,
            ..
        } = self;
        let kind = self.mode.steps_type();
        writeln!(
            sm,
            "#NOTES:\n     {kind}:\n     {description}:\n     {difficulty}:\n     {level}:\n     0,0,0,0,0:"
        )
        .expect("a String takes all");
        let columns = self.mode.arrows().len() * self.mode.pads();
        let (last, _) = self.notes.keys().next_back().copied().unwrap_or_default();
        for measure in 0..=last / ROWS_PER_MEASURE {
            if measure > 0 {
                sm.push_str(",\n");
            }
            let start = measure * ROWS_PER_MEASURE;
            let notes = self.notes.range((start, 0)..(start + ROWS_PER_MEASURE, 0));
            // With as few lines as possible, as the games write it: at least four.
            let step = notes.clone().fold(ROWS_PER_BEAT, |step, ((row, _), _)| {
                greatest_common_divisor(step, row - start)
            });
            let mut lines = vec!["0".repeat(columns); (ROWS_PER_MEASURE / step) as usize];
            for ((row, column), note) in notes {
                let note = match note {
                    Note::Tap => "1",
                    Note::Hold => "2",
                    Note::End => "3",
                };
                let line = &mut lines[((row - start) / step) as usize];
                line.replace_range(*column..=*column, note);
            }
            for line in lines {
                sm.push_str(&line);
                sm.push('\n');
            }
        }
        sm.push_str(";\n");
    }
}

fn greatest_common_divisor(a: u32, b: u32) -> u32 {
    if b == 0 {
        a
    } else {
        greatest_common_divisor(b, a % b)
    }
}

/// The names of the game, and those of others that `ITGmania` knows.
fn difficulty(name: &str) -> Option<&'static str> {
    match name.to_lowercase().as_str() {
        "beginner" => Some("Beginner"),
        "easy" | "basic" | "light" => Some("Easy"),
        "medium" | "another" | "trick" | "standard" | "difficult" => Some("Medium"),
        "hard" | "ssr" | "maniac" | "heavy" => Some("Hard"),
        "smaniac" | "challenge" | "expert" | "oni" => Some("Challenge"),
        "edit" => Some("Edit"),
        _ => None,
    }
}

/// Reads the steps of one pad. An error says what the chart has.
fn read_pad(
    mode: Mode,
    pad: usize,
    steps: &str,
    notes: &mut BTreeMap<(u32, usize), Note>,
) -> Result<(), String> {
    let steps = steps.chars().filter(|character| !character.is_whitespace());
    let steps = steps.collect::<String>();
    let mut rest = steps.as_str();
    let mut row = 0_u32;
    let mut length = EIGHTH;
    // The start of the hold that is open in each column.
    let mut open = BTreeMap::new();
    while let Some(first) = rest.chars().next() {
        let after = &rest[first.len_utf8()..];
        let bracket = match first {
            '(' => Some(12),
            '[' => Some(8),
            '{' => Some(3),
            '`' => Some(1),
            ')' | ']' | '}' | '\'' | '>' => Some(EIGHTH),
            // Old files have `<...>` for what is now `...'. A jump has no reason for a 0.
            '<' if is_old_192(after) => Some(1),
            _ => None,
        };
        if let Some(bracket) = bracket {
            length = bracket;
            rest = after;
            continue;
        }
        let step;
        (step, rest) = if first == '<' {
            after.split_once('>').ok_or("a `<` without a `>`")?
        } else {
            let is_hold = after.starts_with('!');
            let end = rest.char_indices().nth(if is_hold { 3 } else { 1 });
            rest.split_at(end.map_or(rest.len(), |(end, _)| end))
        };
        for (column, note) in read_step(mode, step)? {
            let column = pad * mode.arrows().len() + column;
            // The next step on the same arrow ends a hold, and is not one of its own.
            let note = match (open.entry(column), note) {
                (Entry::Occupied(hold), _) => {
                    hold.remove();
                    Note::End
                }
                (Entry::Vacant(place), Note::Hold) => {
                    place.insert(row);
                    Note::Hold
                }
                (Entry::Vacant(_), note) => note,
            };
            notes.insert((row, column), note);
        }
        row = row.checked_add(length).ok_or("too many steps")?;
    }
    match open.values().min() {
        Some(row) => Err(format!(
            "a hold without an end, in measure {}",
            row / ROWS_PER_MEASURE + 1
        )),
        None => Ok(()),
    }
}

fn is_old_192(after: &str) -> bool {
    let end = after.find('>').unwrap_or(after.len());
    after[..end].contains('0')
}

/// All arrows at one time: `7`, `7!4`, or what is in `<...>`. After a `!` is what is held of the character before it.
fn read_step(mode: Mode, step: &str) -> Result<BTreeMap<usize, Note>, String> {
    let mut notes = BTreeMap::new();
    let mut characters = step.chars();
    let mut has_step = false;
    while let Some(character) = characters.next() {
        let (character, note) = if character == '!' {
            let held = characters.next().filter(|_| has_step);
            (held.ok_or("a `!` in a wrong place")?, Note::Hold)
        } else {
            (character, Note::Tap)
        };
        has_step = note == Note::Tap;
        let unknown = || format!("the step `{character}`, which is not one of its pad");
        for arrow in arrows(character).ok_or_else(unknown)? {
            let mut columns = mode.arrows().iter();
            let column = columns.position(|own| own == arrow).ok_or_else(unknown)?;
            if note == Note::Hold {
                notes.insert(column, note);
            } else {
                notes.entry(column).or_insert(note);
            }
        }
    }
    Ok(notes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(mode: Mode, pads: &[&str]) -> Result<BTreeMap<(u32, usize), Note>, String> {
        let mut notes = BTreeMap::new();
        for (pad, steps) in pads.iter().enumerate() {
            read_pad(mode, pad, steps, &mut notes)?;
        }
        Ok(notes)
    }

    /// Such as `0:LR` for left and right on row 0. A hold is `l`, and its end `-L`.
    fn shown(mode: Mode, pads: &[&str]) -> String {
        let names = match mode {
            Mode::Solo => ["L", "Q", "D", "U", "E", "R"].as_slice(),
            _ => &["L", "D", "U", "R", "L2", "D2", "U2", "R2"],
        };
        let mut rows = BTreeMap::<u32, String>::new();
        for ((row, column), note) in read(mode, pads).unwrap() {
            let name = names[column];
            let shown = match note {
                Note::Tap => name.to_owned(),
                Note::Hold => name.to_lowercase(),
                Note::End => format!("-{name}"),
            };
            rows.entry(row).or_default().push_str(&shown);
        }
        let rows = rows.iter().map(|(row, notes)| format!("{row}:{notes}"));
        rows.collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn single_steps() {
        for (steps, expected) in [
            ("48 26\n0B", "0:L 24:U 48:D 72:R 120:LR"),
            ("1379A5", "0:LD 24:DR 48:LU 72:UR 96:DU"),
            // The length of the steps in each bracket.
            (
                "(44)[44]{44}`44'44",
                "0:L 12:L 24:L 32:L 40:L 43:L 46:L 47:L 48:L 72:L",
            ),
            // The arrow after the `!` is held, until its next step.
            ("7!404 4", "0:lU 48:-L 72:L"),
            ("B!602080B", "0:Lr 48:D 96:U 144:L-R"),
            ("8!800(A)", "0:u 72:D-U"),
            // A new hold on an arrow that is held only ends it.
            ("4!44!44", "0:l 24:-L 48:L"),
        ] {
            assert_eq!(shown(Mode::Single, &[steps]), expected, "{steps}");
        }
    }

    /// `ITGmania` drops each second one of them. The text of the format has all.
    #[test]
    fn jumps_have_all_their_arrows() {
        for (steps, expected) in [
            ("<46>0", "0:LR"),
            ("<46A>8", "0:LDUR 24:U"),
            ("(<46>8)", "0:LR 12:U"),
            ("<4!46>00B", "0:lR 72:-LR"),
            ("<4!46!6>B", "0:lr 24:-L-R"),
            // Old files have 192nds in the same brackets.
            ("<4000>8", "0:L 4:U"),
        ] {
            assert_eq!(shown(Mode::Single, &[steps]), expected, "{steps}");
        }
        for steps in ["<MB>", "<LE>", "<IH>", "<46M>"] {
            assert_eq!(shown(Mode::Solo, &[steps]), "0:LQER", "{steps}");
        }
    }

    #[test]
    fn two_pads() {
        assert_eq!(
            shown(Mode::Double, &["4!4004", "0660"]),
            "0:l 24:R2 48:R2 72:-L"
        );
        assert_eq!(shown(Mode::Couple, &["", "1"]), "0:L2D2");
        assert_eq!(shown(Mode::Solo, &["CDEFGHIJKL"]).split(' ').count(), 10);
    }

    #[test]
    fn what_is_not_clear_is_an_error() {
        for (steps, reason) in [
            ("4X", "the step `X`, which is not one of its pad"),
            ("C", "the step `C`, which is not one of its pad"),
            ("<46", "a `<` without a `>`"),
            ("4!", "a `!` in a wrong place"),
            ("!4", "a `!` in a wrong place"),
            ("00000000 8!8 4", "a hold without an end, in measure 2"),
        ] {
            assert_eq!(read(Mode::Single, &[steps]).unwrap_err(), reason, "{steps}");
        }
    }

    #[test]
    fn a_measure_has_few_lines() {
        let lines = |steps: &str| {
            let tag = crate::tags::read(&format!("#SINGLE:PARTY:9:{steps};"));
            let mut sm = String::new();
            let chart = Chart::read(Mode::Single, &tag[0]).unwrap().unwrap();
            chart.write(&mut sm);
            let head =
                "#NOTES:\n     dance-single:\n     PARTY:\n     Edit:\n     9:\n     0,0,0,0,0:\n";
            let notes = sm.strip_prefix(head).unwrap().split(",\n");
            notes
                .map(|measure| measure.lines().filter(|line| line.len() == 4).count())
                .collect::<Vec<_>>()
        };
        assert_eq!(lines("80000000 00000000 88000000"), [4, 4, 8]);
        assert_eq!(lines("[8 8]000000"), [24]);
        assert_eq!(lines("`88'"), [192]);
    }
}
