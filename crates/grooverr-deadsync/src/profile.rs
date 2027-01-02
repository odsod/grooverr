//! Reads and changes `profile.ini`, the file of a player.
//!
//! The folder of a player also has files with login keys. Nothing here opens them.

use std::{fs, io, path::Path};

use deadsync_profile::{
    PROFILE_DISPLAY_NAME_KEY, PROFILE_GUID_KEY, PROFILE_INITIALS_KEY, PROFILE_SECTION,
    folder_name_for_display, generate_profile_guid, initials_from_name, read_userprofile_identity,
    read_userprofile_initials_content,
};

/// What the file says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    /// Who it is, for the game.
    pub guid: String,
    /// The name of the player.
    pub name: String,
    /// The short name.
    pub initials: Option<String>,
}

/// The name of the file in the folder of a player.
pub const FILE: &str = "profile.ini";

/// The profile in a folder. Nothing if the folder is not one of a player.
///
/// # Errors
///
/// If the file is there and cannot be read.
pub fn read(folder: &Path) -> io::Result<Option<Profile>> {
    match fs::read_to_string(folder.join(FILE)) {
        Ok(ini) => Ok(parse(&ini)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// What a `profile.ini` says. Nothing if it has no `Guid`: the game gives it one at its next start.
#[must_use]
pub fn parse(ini: &str) -> Option<Profile> {
    let (guid, name) = read_userprofile_identity(ini);
    let guid = guid?;
    Some(Profile {
        name: name.unwrap_or_else(|| guid.clone()),
        guid,
        initials: read_userprofile_initials_content(ini),
    })
}

/// A new `profile.ini`, with a new `Guid`. The game adds the rest when it loads the profile.
#[must_use]
pub fn new_ini(name: &str, initials: Option<&str>) -> String {
    let guid = generate_profile_guid();
    let initials = initials.map_or_else(|| initials_from_name(name), str::to_owned);
    format!(
        "[{PROFILE_SECTION}]\n{PROFILE_GUID_KEY}={guid}\n{PROFILE_DISPLAY_NAME_KEY}={name}\n{PROFILE_INITIALS_KEY}={initials}\n"
    )
}

/// The same file with another name.
#[must_use]
pub fn with_name(ini: &str, name: &str) -> String {
    with_value(ini, PROFILE_DISPLAY_NAME_KEY, name)
}

/// The same file with other initials. Without any, they are made from the name, as the game does.
#[must_use]
pub fn with_initials(ini: &str, initials: Option<&str>) -> String {
    let initials = initials.map_or_else(
        || {
            let name = parse(ini).map(|profile| profile.name);
            initials_from_name(&name.unwrap_or_default())
        },
        str::to_owned,
    );
    with_value(ini, PROFILE_INITIALS_KEY, &initials)
}

/// The folder for a new player: the name, with a number if there is one already. `existing` are the names that are there.
#[must_use]
pub fn folder_name(name: &str, guid: &str, existing: &[String]) -> String {
    folder_name_for_display(name, guid, existing)
}

/// Writes one value of the first section of the player, and keeps all other lines as they are.
fn with_value(ini: &str, key: &str, value: &str) -> String {
    let new_line = format!("{key}={value}");
    let mut lines: Vec<&str> = ini.lines().collect();
    let Some(section) = lines.iter().position(|line| is_player_section(line)) else {
        // Only a file without a `Guid` has no such section, and that is not a player.
        return ini.to_owned();
    };
    let start = section + 1;
    let length = lines[start..]
        .iter()
        .position(|line| line.trim().starts_with('['))
        .unwrap_or(lines.len() - start);
    let old = lines[start..start + length]
        .iter()
        .position(|line| has_key(line, key));
    match old {
        Some(old) => lines[start + old] = &new_line,
        None => lines.insert(start, &new_line),
    }
    lines.join("\n") + "\n"
}

fn is_player_section(line: &str) -> bool {
    line.trim()
        .strip_prefix('[')
        .and_then(|line| line.strip_suffix(']'))
        .is_some_and(|name| name.trim().eq_ignore_ascii_case(PROFILE_SECTION))
}

fn has_key(line: &str, key: &str) -> bool {
    line.split_once('=')
        .is_some_and(|(name, _)| name.trim().eq_ignore_ascii_case(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    const INI: &str = "[PlayerOptionsSingles]\nSpeed=M600\n\n[userprofile]\nGuid=0f8fad5b-d9cb-469f-a165-70867728950e\n\
        displayname = Alice\nPlayerInitials=ALIC\nMaxHeartRate=190\n\n[Stats]\nDisplayName=not this\n";

    fn names(ini: &str) -> (String, String) {
        let profile = parse(ini).unwrap();
        (profile.name, profile.initials.unwrap())
    }

    #[test]
    fn a_new_name_changes_one_line() {
        let changed = with_name(INI, "Bob");
        assert_eq!(
            changed,
            INI.replace("displayname = Alice", "DisplayName=Bob")
        );
        assert_eq!(names(&changed), ("Bob".into(), "ALIC".into()));
    }

    #[test]
    fn initials_are_made_from_the_name() {
        let chosen = with_initials(INI, Some("A!"));
        assert_eq!(names(&chosen), ("Alice".into(), "A!".into()));
        assert_eq!(with_initials(&chosen, None), INI);
    }

    #[test]
    fn a_value_that_is_missing_is_added() {
        let short = "[userprofile]\nGuid=0f8fad5b-d9cb-469f-a165-70867728950e";
        let changed = with_initials(&with_name(short, "Bob"), Some("BOB"));
        assert_eq!(names(&changed), ("Bob".into(), "BOB".into()));
    }

    #[test]
    fn a_new_file_is_a_player() {
        let new = new_ini("Alice Smith", None);
        assert_eq!(names(&new), ("Alice Smith".into(), "ALIC".into()));
    }

    #[test]
    fn a_file_without_a_guid_is_no_player() {
        assert!(parse("[userprofile]\nDisplayName=Alice\n").is_none());
    }
}
