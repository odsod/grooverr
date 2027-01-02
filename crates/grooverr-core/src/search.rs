//! How `search()` reads text (ADR-0055): `jpop`, `j-pop` and `j pop` are the same.
//!
//! [`spellings`] makes the text to look in, and [`Question`] what to look for. All lists use both, so that the same words find the
//! same everywhere.

use crate::text::fold;

/// How many neighbors are one word too, such as `D.D.R` and `ddr`.
const LONGEST: usize = 3;

/// The words of a text without capitals, accents and signs, and then each two and three neighbors as one word.
#[must_use]
pub fn spellings(text: &str) -> String {
    let text = fold(text);
    let words: Vec<&str> = words_of(&text).collect();
    let mut all = words.join(" ");
    for length in 2..=LONGEST {
        for neighbors in words.windows(length) {
            all.push(' ');
            all.extend(neighbors.iter().copied());
        }
    }
    all
}

/// The words that somebody looks for. All must be there, and only the last can be unfinished.
#[derive(Debug)]
pub struct Question {
    /// For each word, its spellings. One of them is enough.
    words: Vec<Vec<Spelling>>,
    /// All words as one.
    joined: String,
}

/// One way to write a word. With a space in it, it is some words next to each other.
#[derive(Debug)]
struct Spelling {
    text: String,
    is_unfinished: bool,
}

impl Question {
    /// Reads what somebody typed.
    #[must_use]
    pub fn new(text: &str) -> Self {
        let text = fold(text);
        // `j-pop` is one word with two parts.
        let words: Vec<Vec<&str>> = text
            .split_whitespace()
            .map(|word| words_of(word).collect::<Vec<_>>())
            .filter(|parts| !parts.is_empty())
            .collect();
        let joined: Vec<String> = words.iter().map(|parts| parts.concat()).collect();
        let spellings_of = |index: usize| {
            let mut spellings = Vec::new();
            if words[index].len() > 1 {
                spellings.push(Spelling {
                    text: words[index].join(" "),
                    is_unfinished: index + 1 == words.len(),
                });
            }
            // Alone, and with its neighbors: `hard core` is also `hardcore`.
            for start in (index + 1).saturating_sub(LONGEST)..=index {
                for end in index + 1..=words.len().min(start + LONGEST) {
                    spellings.push(Spelling {
                        text: joined[start..end].concat(),
                        is_unfinished: end == words.len(),
                    });
                }
            }
            spellings
        };
        Self {
            words: (0..words.len()).map(spellings_of).collect(),
            joined: joined.concat(),
        }
    }

    /// The question for FTS5, for a table that has [`spellings`].
    #[must_use]
    pub fn to_fts5(&self) -> String {
        if self.words.is_empty() {
            // Finds nothing. An empty text is an error.
            return "\"\"".to_owned();
        }
        let one_of = |spellings: &Vec<Spelling>| {
            let all: Vec<String> = spellings
                .iter()
                .map(|spelling| {
                    let star = if spelling.is_unfinished { "*" } else { "" };
                    format!("\"{}\"{star}", spelling.text)
                })
                .collect();
            format!("({})", all.join(" OR "))
        };
        let all: Vec<String> = self.words.iter().map(one_of).collect();
        all.join(" AND ")
    }

    /// If the text has all words. It finds what FTS5 finds, for lists that are too short for a table of their own.
    #[must_use]
    pub fn fits(&self, text: &str) -> bool {
        self.is_in(&spellings(text), true)
    }

    /// How well the name of a thing fits, the best first: 0 is the same name, 1 has all words, 2 has the last one unfinished, and 3
    /// does not have them, because something else of the thing has.
    #[must_use]
    pub fn rank(&self, name: &str) -> u8 {
        let folded = fold(name);
        let name = spellings(name);
        if words_of(&folded).collect::<String>() == self.joined {
            0
        } else if self.is_in(&name, false) {
            1
        } else if self.is_in(&name, true) {
            2
        } else {
            3
        }
    }

    fn is_in(&self, spellings: &str, can_be_unfinished: bool) -> bool {
        let text = format!(" {spellings} ");
        let has = |spelling: &Spelling| {
            let end = if spelling.is_unfinished && can_be_unfinished {
                ""
            } else {
                " "
            };
            text.contains(&format!(" {}{end}", spelling.text))
        };
        !self.words.is_empty() && self.words.iter().all(|word| word.iter().any(has))
    }
}

fn words_of(text: &str) -> impl Iterator<Item = &str> {
    text.split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fits(question: &str, text: &str) -> bool {
        Question::new(question).fits(text)
    }

    #[test]
    fn a_word_is_found_in_all_its_spellings() {
        for spellings in [
            vec!["jpop", "j-pop", "j pop", "J-POP"],
            vec!["hardcore", "hard-core", "hard core"],
            vec!["ddr", "d.d.r", "d d r"],
            vec!["max300", "max 300", "MAX-300"],
            vec!["dont stop", "don't stop"],
            vec!["pokemon", "Pokémon"],
            vec![
                "dancedancerevolution",
                "dance dance revolution",
                "DanceDance Revolution",
            ],
        ] {
            for question in &spellings {
                for text in &spellings {
                    assert!(
                        fits(question, &format!("The {text} Mix")),
                        "{question} in {text}"
                    );
                }
            }
        }
    }

    #[test]
    fn only_the_last_word_can_be_unfinished() {
        for (question, expected) in [
            ("late mix", true),
            ("mix late", true),
            ("late m", true),
            ("latem", true),
            ("lat mix", false),
            ("ate", false),
            ("late mix 2", false),
            ("j pop", false),
            ("!!!", false),
        ] {
            assert_eq!(
                fits(question, "Late Mix, by Jo Smith: Popcorn"),
                expected,
                "{question}"
            );
        }
    }

    #[test]
    fn the_same_name_comes_first() {
        let rank = |name| Question::new("max 300").rank(name);
        let names = [
            "MAX300",
            "Max 300 (Super Mix)",
            "MAX 3000",
            "Healing Vision",
        ];
        assert_eq!(names.map(rank), [0, 1, 2, 3]);
        assert_eq!(Question::new("!").rank("?"), 0);
    }
}
