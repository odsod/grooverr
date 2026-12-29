//! The place of a series, as a number at the start of its name in a file: `03 ITL` (ADR-0034).
//!
//! DeadSync compares names as text, so the number has two digits. Only files have it: nothing in the API shows it in a name.

/// The last place that two digits can say.
pub const LAST_POSITION: i32 = 99;

/// The place and the name in the text of a file.
#[must_use]
pub fn split(text: &str) -> (Option<i32>, &str) {
    let numbered = text.split_once(' ').filter(|(number, _)| {
        number.len() == 2 && number.bytes().all(|letter| letter.is_ascii_digit())
    });
    let position = numbered.and_then(|(number, _)| number.parse().ok());
    match (position, numbered.map(|(_, name)| name)) {
        (Some(position @ 1..), Some(name)) if !name.is_empty() && !name.starts_with(' ') => {
            (Some(position), name)
        }
        _ => (None, text),
    }
}

/// The text of a file for a place and a name.
#[must_use]
pub fn join(position: Option<i32>, name: &str) -> String {
    match position {
        Some(position) => format!("{position:02} {name}"),
        None => name.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_goes_into_a_name_and_out_of_it() {
        for (position, text) in [
            (Some(1), "01 ITL"),
            (Some(42), "42 In The Groove"),
            (None, "ITL"),
        ] {
            let (found, name) = split(text);
            assert_eq!(found, position, "{text}");
            assert_eq!(join(found, name), text);
        }
    }

    #[test]
    fn other_numbers_are_a_part_of_the_name() {
        for text in [
            "00 ITL", "1 ITL", "100 ITL", "01", "01 ", "01ITL", "01  ITL", "+1 ITL", "ÅÄ ITL",
        ] {
            assert_eq!(split(text), (None, text));
        }
    }
}
