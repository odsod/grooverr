//! IDs that people can read, made from a name (ADR-0022).

use sha2::{Digest, Sha256};
use unicode_normalization::UnicodeNormalization;

/// The longest slug in an ID.
const MAX_SLUG: usize = 40;

/// The ID of something that is known by its name alone, such as a pack: `Get Lucky` is `get-lucky-c86adc`.
#[must_use]
pub fn from_name(name: &str) -> String {
    from_name_and(name, name)
}

/// The ID of something that needs more than its name to be known, such as a library by its full path.
///
/// `hashed` has all that tells it apart from others with the same name.
#[must_use]
pub fn from_name_and(name: &str, hashed: &str) -> String {
    let hash = &sha256(hashed.nfc().collect::<String>().as_bytes())[..6];
    let slug = slug::slugify(name);
    let slug = shorten(&slug);
    if slug.is_empty() {
        hash.to_owned()
    } else {
        format!("{slug}-{hash}")
    }
}

/// The SHA-256 of `bytes`, as text.
#[must_use]
pub fn sha256(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// Cuts at the last whole word that fits, or in the first word if that alone is too long.
fn shorten(slug: &str) -> &str {
    if slug.len() <= MAX_SLUG {
        return slug;
    }
    // A slug has only ASCII, so each byte is a character. The next one may be the end of a word that fits.
    let end = slug[..=MAX_SLUG].rfind('-').unwrap_or(MAX_SLUG);
    &slug[..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_keep_their_ids() {
        for (name, id) in [
            ("Get Lucky", "get-lucky-c86adc"),
            ("Sorry", "sorry-"),
            ("Sorry!", "sorry-"),
            ("Человек-Клубок", "chelovek-klubok-"),
            ("東京", "dong-jing-"),
            ("Not For Me", "not-for-me-"),
        ] {
            assert!(
                from_name(name).starts_with(id),
                "{name}: {}",
                from_name(name)
            );
        }
        assert_ne!(from_name("Sorry"), from_name("Sorry!"));
    }

    #[test]
    fn a_name_without_letters_is_only_a_hash() {
        assert_eq!(from_name("!!!").len(), 6);
    }

    #[test]
    fn both_unicode_forms_are_the_same_name() {
        assert_eq!(from_name("Caf\u{e9}"), from_name("Cafe\u{301}"));
    }

    #[test]
    fn a_long_name_ends_with_a_whole_word() {
        let exact = "a234567890 b234567890 c234567890 d234567 more";
        assert!(from_name(exact).starts_with("a234567890-b234567890-c234567890-d234567-"));
        assert_eq!(from_name(exact).len(), 40 + 7);
        assert_eq!(from_name(&"x".repeat(50)).len(), 40 + 7);
    }
}
