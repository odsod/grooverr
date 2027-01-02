//! The borders between the crates and the modules (ADR-0016).

use std::{collections::BTreeMap, fs, path::Path, process::Command};

use serde_json::Value as Json;

/// What each crate may use of ours, and which crates from outside it must not have.
const CRATES: &[(&str, &[&str], &[&str])] = &[
    ("grooverr-proto", &[], &["tokio", "rusqlite", "reqwest"]),
    (
        "grooverr-core",
        &["grooverr-proto"],
        &["tokio", "rusqlite", "reqwest", "jiff"],
    ),
    (
        "grooverr-deadsync",
        &[
            "grooverr-core",
            "grooverr-dwi",
            "grooverr-proto",
            "movement-rating",
        ],
        &["rusqlite", "reqwest"],
    ),
    ("movement-rating", &[], &[]),
    (
        "grooverr-sites",
        &["grooverr-core", "grooverr-proto"],
        &["rusqlite", "rssp"],
    ),
    (
        "grooverr-dwi",
        &[],
        &["tokio", "rusqlite", "reqwest", "rssp"],
    ),
    ("deadsync-judge", &[], &["rusqlite", "reqwest"]),
    (
        "grooverr",
        &[
            "grooverr-core",
            "grooverr-deadsync",
            "grooverr-sites",
            "grooverr-proto",
        ],
        &["rssp"],
    ),
];

/// The order of the schema (ADR-0022). A module uses only those before it, and `server`. A part of a service, such as
/// `UserAccess`, is a module below that of the service.
const MODULES: &[&str] = &[
    "event",
    "step_artist",
    "song_folder",
    "series",
    "pack",
    "song",
    "chart",
    "game",
    "course",
    "library",
    "site",
    "site_profile",
    "player",
    "game_profile",
    "favorite",
    "playlist",
    "play",
    "user",
    "api_key",
    "session",
    "release",
    "publication_stats",
    "publication",
    "publication_song",
    "site_play",
    "download",
    "health_issue",
    "job",
    "activity",
];

#[test]
fn crates_use_only_what_they_may() {
    let metadata = Command::new(env!("CARGO"))
        .args([
            "metadata",
            "--format-version=1",
            "--no-deps",
            "--offline",
            "--locked",
        ])
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .unwrap();
    let metadata = serde_json::from_slice::<Json>(&metadata.stdout).unwrap();
    let packages = metadata["packages"].as_array().unwrap().iter();
    let mut packages = packages
        .map(|package| {
            let dependencies = package["dependencies"].as_array().unwrap().iter();
            // Only those of the program, not those of its tests.
            let dependencies = dependencies.filter(|dependency| dependency["kind"].is_null());
            let names = dependencies
                .map(|dependency| dependency["name"].as_str().unwrap())
                .collect::<Vec<_>>();
            (package["name"].as_str().unwrap(), names)
        })
        .collect::<BTreeMap<_, _>>();
    // Another program can take it as it is.
    assert_eq!(packages["movement-rating"], [] as [&str; 0]);
    for (name, allowed, forbidden) in CRATES {
        for dependency in packages.remove(name).unwrap() {
            let ours = CRATES.iter().any(|(name, ..)| *name == dependency);
            assert!(
                !ours || allowed.contains(&dependency),
                "{name} must not use {dependency}"
            );
            assert!(
                !forbidden.contains(&dependency),
                "{name} must not use {dependency}"
            );
        }
    }
    assert!(
        packages.is_empty(),
        "a new crate needs a line in ADR-0016 and here: {packages:?}"
    );
}

#[test]
fn modules_follow_the_order() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    for entry in fs::read_dir(&source).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_stem().unwrap().to_str().unwrap().to_owned();
        if ["main", "lib", "app", "server"].contains(&name.as_str()) {
            continue;
        }
        let place = MODULES.iter().position(|module| *module == name);
        let place = place.unwrap_or_else(|| panic!("{name} is not in the order of the schema"));
        for file in files(&path) {
            for used in used_modules(&fs::read_to_string(&file).unwrap()) {
                let later = MODULES.iter().skip(place + 1).any(|module| *module == used);
                assert!(
                    !later,
                    "{} uses {used}, which comes after it",
                    file.display()
                );
            }
        }
    }
    for file in files(&source.join("server")) {
        for used in used_modules(&fs::read_to_string(&file).unwrap()) {
            assert!(
                !MODULES.contains(&used.as_str()),
                "{} uses {used}",
                file.display()
            );
        }
    }
}

/// A file, or all files in a folder.
fn files(path: &Path) -> Vec<std::path::PathBuf> {
    if path.is_file() {
        return vec![path.to_owned()];
    }
    fs::read_dir(path)
        .unwrap()
        .flat_map(|entry| files(&entry.unwrap().path()))
        .collect()
}

/// The modules after `crate::`, also in `use crate::{app::App, server::{...}, user}`.
fn used_modules(source: &str) -> Vec<String> {
    let mut used = Vec::new();
    for after in source.split("crate::").skip(1) {
        let Some(list) = after.strip_prefix('{') else {
            used.push(word(after));
            continue;
        };
        let mut depth = 0;
        let mut start = true;
        for (place, letter) in list.char_indices() {
            match letter {
                '{' => depth += 1,
                '}' if depth == 0 => break,
                '}' => depth -= 1,
                ',' if depth == 0 => start = true,
                letter if start && letter.is_alphabetic() => {
                    used.push(word(&list[place..]));
                    start = false;
                }
                _ => {}
            }
        }
    }
    used
}

fn word(text: &str) -> String {
    text.chars()
        .take_while(|letter| letter.is_alphanumeric() || *letter == '_')
        .collect()
}

#[test]
fn used_modules_are_found() {
    let source = "use crate::{\n    app::App,\n    server::{error, page::{self, Page}},\n    user,\n};\nuse crate::song::get;";
    assert_eq!(used_modules(source), ["app", "server", "user", "song"]);
}
