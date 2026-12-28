//! Text that people look for.

use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

/// The text without capitals and accents, so that `Émilie` is found with `emilie`.
#[must_use]
pub fn fold(text: &str) -> String {
    text.nfkd()
        .filter(|letter| !is_combining_mark(*letter))
        .flat_map(char::to_lowercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capitals_and_accents_do_not_count() {
        assert_eq!(fold("Émilie ＤＪ"), "emilie dj");
    }
}
