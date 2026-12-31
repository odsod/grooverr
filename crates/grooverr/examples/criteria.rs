//! `mise run criteria`: the acceptance criteria of all PRDs, with their tests and if they pass (ADR-0029).
//!
//! A test has the name of its criterion: `players_ac9_key_same_as_person` is one for AC-9 of `docs/prd/players.md`. So does a
//! function of `validate`, which needs a real library. This only says that there is one: it does not run it.

use std::{collections::BTreeMap, fs, path::Path, process::Command};

use anyhow::Context;

fn main() -> anyhow::Result<()> {
    let results = run_tests()?;
    let validated = functions_of_validate()?;
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/prd");
    let mut files = fs::read_dir(folder)?
        .map(|entry| Ok(entry?.path()))
        .collect::<anyhow::Result<Vec<_>>>()?;
    files.sort();
    let mut proved = 0;
    let mut only_validated = 0;
    let mut total = 0;
    for file in files {
        let prd = file
            .file_stem()
            .and_then(|name| name.to_str())
            .context("a PRD has a name")?;
        for (number, text) in criteria(&fs::read_to_string(&file)?) {
            let names_it = |name: &str| is_for(name, prd, number);
            let tests = results.iter().filter(|(name, _)| names_it(name));
            let tests = tests.collect::<Vec<_>>();
            let validated = validated.iter().filter(|name| names_it(name));
            let validated = validated.collect::<Vec<_>>();
            let state = match tests.as_slice() {
                [] if text.contains("_Check: manual._") => "by a person",
                [] if text.contains("_Check: page flow._") => "by a flow",
                [] if !validated.is_empty() => "by validate",
                [] => "no test",
                tests if tests.iter().all(|(_, passed)| **passed) => "passed",
                _ => "FAILED",
            };
            total += 1;
            proved += usize::from(state == "passed");
            only_validated += usize::from(state == "by validate");
            println!("{state:<12} {prd} AC-{number}: {}", first_words(&text));
            for (name, _) in tests {
                println!("{:<12}   {name}", "");
            }
            for name in validated {
                println!("{:<12}   validate: {name}", "");
            }
        }
    }
    println!("\n{proved} of {total} are proved by a test.");
    println!(
        "{only_validated} more are checked only by `mise run validate <folder>`, which did not run now."
    );
    Ok(())
}

/// If a test or function has the name of a criterion. It can prove more than one: `library_ac3_ac13_...`.
fn is_for(name: &str, prd: &str, number: u32) -> bool {
    let prefix = format!("{}_", prd.replace('-', "_"));
    let words = name.strip_prefix(&prefix).unwrap_or_default().split('_');
    let mut proved = words.take_while(|word| word.starts_with("ac"));
    proved.any(|word| word == format!("ac{number}"))
}

/// The names of all functions of `validate`.
fn functions_of_validate() -> anyhow::Result<Vec<String>> {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples");
    let mut code = fs::read_to_string(examples.join("validate.rs"))?;
    for file in fs::read_dir(examples.join("validate"))? {
        code += &fs::read_to_string(file?.path())?;
    }
    let names = code.split("fn ").skip(1);
    let names = names.filter_map(|text| text.split('(').next());
    Ok(names.map(ToOwned::to_owned).collect())
}

/// Each test by its name without the module, and if it passed.
fn run_tests() -> anyhow::Result<BTreeMap<String, bool>> {
    let output = Command::new(env!("CARGO"))
        .args([
            "nextest",
            "run",
            "--locked",
            "--workspace",
            "--no-fail-fast",
            "--color=never",
        ])
        .args([
            "--status-level=pass",
            "--final-status-level=none",
            "--cargo-quiet",
        ])
        .output()?;
    let lines = String::from_utf8(output.stderr)?;
    let results = lines.lines().filter_map(|line| {
        let mut words = line.split_whitespace();
        let passed = match words.next()? {
            "PASS" => true,
            "FAIL" | "ABORT" | "TIMEOUT" => false,
            _ => return None,
        };
        let name = words.last()?.rsplit("::").next()?;
        Some((name.to_owned(), passed))
    });
    let results = results.collect::<BTreeMap<_, _>>();
    anyhow::ensure!(!results.is_empty(), "no test did run:\n{lines}");
    Ok(results)
}

/// The number and the text of each `1. **AC-1** ...`.
fn criteria(prd: &str) -> Vec<(u32, String)> {
    prd.split("**AC-")
        .skip(1)
        .filter_map(|part| {
            let (number, text) = part.split_once("**")?;
            // The last one ends at the next heading.
            let text = text.split("\n#").next()?;
            let words = text.split_whitespace().collect::<Vec<_>>();
            Some((number.parse().ok()?, words.join(" ")))
        })
        .collect()
}

fn first_words(text: &str) -> String {
    const LENGTH: usize = 90;
    let text = text.split(" _Check:").next().unwrap_or(text);
    let short = text.chars().take(LENGTH).collect::<String>();
    if short.len() < text.len() {
        short + "..."
    } else {
        short
    }
}
