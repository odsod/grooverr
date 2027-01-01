//! The copy that a file sync tool makes when both sides changed a file.

const MARK: &str = ".sync-conflict-";

/// The name of the file that this is a conflict copy of, such as `favorites.txt` for
/// `favorites.sync-conflict-20270101-094500-ABCDEFG.txt`. Nothing if it is no copy.
///
/// Only the names of Syncthing count. A looser rule takes files that a person named so.
#[must_use]
pub fn original(name: &str) -> Option<String> {
    let (start, rest) = name.rsplit_once(MARK)?;
    let (tag, extension) = match rest.split_once('.') {
        Some((tag, extension)) => (tag, format!(".{extension}")),
        None => (rest, String::new()),
    };
    let mut parts = tag.split('-');
    let (date, time, device) = (parts.next()?, parts.next()?, parts.next()?);
    let digits =
        |text: &str, length| text.len() == length && text.bytes().all(|byte| byte.is_ascii_digit());
    let is_device = device.len() == 7
        && device
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit());
    if start.is_empty()
        || !digits(date, 8)
        || !digits(time, 6)
        || !is_device
        || parts.next().is_some()
    {
        return None;
    }
    let found = format!("{start}{extension}");
    // A copy can get a conflict too.
    Some(original(&found).unwrap_or(found))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_names_of_the_tool_are_copies() {
        for (name, expected) in [
            (
                "favorites.sync-conflict-20270101-094500-ABCDEF2.txt",
                Some("favorites.txt"),
            ),
            (
                "Warm up. 2.sync-conflict-20270101-094500-ABCDEF2.txt",
                Some("Warm up. 2.txt"),
            ),
            (
                "a.sync-conflict-20270101-094500-ABCDEF2.sync-conflict-20270102-094500-ABCDEF3.txt",
                Some("a.txt"),
            ),
            (
                "README.sync-conflict-20270101-094500-ABCDEF2",
                Some("README"),
            ),
            ("favorites.txt", None),
            ("Conflict.txt", None),
            ("My.sync-conflict-songs.txt", None),
            ("a.sync-conflict-20270101-094500.txt", None),
            ("a.sync-conflict-2027-094500-ABCDEF2.txt", None),
            (".sync-conflict-20270101-094500-ABCDEF2.txt", None),
        ] {
            assert_eq!(original(name).as_deref(), expected, "{name}");
        }
    }
}
