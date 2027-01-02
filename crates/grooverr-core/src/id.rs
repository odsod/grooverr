//! IDs that people can read, made from a name (ADR-0022).

use std::fmt::Write as _;

use sha2::{Digest, Sha256};
use unicode_normalization::UnicodeNormalization;

/// The longest slug in an ID.
const MAX_SLUG: usize = 40;

/// The ID of something that is known by its name alone, such as a pack: `Get Lucky` is `get-lucky-c86adc`.
#[must_use]
pub fn from_name(name: &str) -> String {
    from_name_and(name, name)
}

/// The ID of something that is known by its name alone and is not cut, such as a publication: `G. Rosewood` is
/// `g-rosewood`.
#[must_use]
pub fn from_name_alone(name: &str) -> String {
    let slug = slug::slugify(name);
    if slug.is_empty() {
        sha256(name.nfc().collect::<String>().as_bytes())[..6].to_owned()
    } else {
        slug
    }
}

/// The ID of something that needs more than its name to be known, such as a folder by its directory.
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

/// The path of the parent of a resource: `users/alice` for `users/alice/api-keys/7` and for `users/alice/access`. Nothing for one that
/// has none.
#[must_use]
pub fn parent(path: &str) -> Option<String> {
    let parts = path.split('/').collect::<Vec<_>>();
    // A singleton has only its name, and no ID.
    let own = if parts.len() % 2 == 0 { 2 } else { 1 };
    let parent = &parts[..parts.len() - own];
    (!parent.is_empty()).then(|| parent.join("/"))
}

/// The SHA-256 of `bytes`, as text.
#[must_use]
pub fn sha256(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(64);
    for byte in Sha256::digest(bytes) {
        write!(text, "{byte:02x}").expect("a text takes all that is written");
    }
    text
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
    fn a_parent_is_the_path_above() {
        for (path, expected) in [
            ("users/alice/api-keys/7", Some("users/alice")),
            ("users/alice/access", Some("users/alice")),
            ("sites/a/profiles/b/plays/c", Some("sites/a/profiles/b")),
            ("users/alice", None),
            ("library", None),
        ] {
            assert_eq!(parent(path).as_deref(), expected);
        }
    }

    #[test]
    fn names_keep_their_ids() {
        for (name, id) in [
            ("Get Lucky", "get-lucky-c86adc"),
            ("Sorry", "sorry-e0025f"),
            ("Sorry!", "sorry-9317a8"),
            ("Человек-Клубок", "chelovek-klubok-14b37d"),
            ("東京", "dong-jing-130016"),
            ("Not For Me", "not-for-me-4e596c"),
        ] {
            assert_eq!(from_name(name), id);
        }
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
    fn names_alone_have_only_their_slug() {
        assert_eq!(from_name_alone("G. Rosewood"), "g-rosewood");
        assert_eq!(from_name_alone("Spooty!"), from_name_alone("Spooty"));
        assert_eq!(from_name_alone("♪").len(), 6);
        let long = "a".repeat(50);
        assert_eq!(from_name_alone(&long), long);
    }

    #[test]
    fn a_long_name_ends_with_a_whole_word() {
        let exact = "a234567890 b234567890 c234567890 d234567 more";
        assert!(from_name(exact).starts_with("a234567890-b234567890-c234567890-d234567-"));
        assert_eq!(from_name(exact).len(), 40 + 7);
        assert_eq!(from_name(&"x".repeat(50)).len(), 40 + 7);
    }
}
