//! Which directories of the server a call may name (ADR-0055).

use std::{
    fs, io,
    path::{Component, Path, PathBuf},
};

use crate::server::error::{self, Error};

/// Says if a directory is one of `data_dirs` or below one, also after all links are followed. Gives it without links. It need not
/// be there yet.
///
/// # Errors
///
/// `INVALID_FIELD` if it is outside, is a file, or cannot be looked at.
pub fn check(data_dirs: &[PathBuf], field: &str, directory: &Path) -> Result<PathBuf, Error> {
    let found = resolve(directory).map_err(|error| {
        let why = format!("`{}` cannot be looked at: {error}.", directory.display());
        error::invalid_field(field, &why)
    })?;
    let is_below =
        |data: &PathBuf| fs::canonicalize(data).is_ok_and(|data| found.starts_with(data));
    if !data_dirs.iter().any(is_below) {
        let all = data_dirs.iter().map(|data| format!("`{}`", data.display()));
        let why = format!(
            "`{}` is outside of what Grooverr can use. It must be in {}. Connect it there where Grooverr is started.",
            directory.display(),
            all.collect::<Vec<_>>().join(" or ")
        );
        return Err(error::invalid_field(field, &why));
    }
    if found.exists() && !found.is_dir() {
        let why = format!("`{}` is a file and not a directory.", directory.display());
        return Err(error::invalid_field(field, &why));
    }
    Ok(found)
}

/// The path without links. What is not there yet can have none.
fn resolve(directory: &Path) -> io::Result<PathBuf> {
    match fs::canonicalize(directory) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        found => return found,
    }
    // A link to something that is gone is there, and nobody knows what it will be.
    let is_link = fs::symlink_metadata(directory).is_ok();
    match (directory.parent(), directory.components().next_back()) {
        (Some(parent), Some(Component::Normal(name))) if !is_link => {
            Ok(resolve(parent)?.join(name))
        }
        _ => Err(io::ErrorKind::NotFound.into()),
    }
}

/// If one of two directories is the other, or is in it. Both are without links.
#[must_use]
pub fn overlap(one: &Path, other: &Path) -> bool {
    one.starts_with(other) || other.starts_with(one)
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;

    #[test]
    fn a_directory_stays_below_the_data() {
        let folder = tempfile::tempdir().unwrap();
        let root = fs::canonicalize(folder.path()).unwrap();
        let data = root.join("data");
        fs::create_dir_all(data.join("songs")).unwrap();
        fs::create_dir(root.join("secret")).unwrap();
        fs::write(data.join("file"), "").unwrap();
        symlink(root.join("secret"), data.join("out")).unwrap();
        symlink(data.join("songs"), data.join("in")).unwrap();
        symlink(root.join("gone"), data.join("nowhere")).unwrap();
        for (directory, expected) in [
            ("data", Some("data")),
            ("data/songs", Some("data/songs")),
            ("data/new/songs", Some("data/new/songs")),
            ("data/in/new", Some("data/songs/new")),
            ("data/out", None),
            ("data/out/new", None),
            ("data/nowhere", None),
            ("data/new/../../secret", None),
            ("data/songs/../../secret", None),
            ("data/file", None),
            ("data/file/new", None),
            ("data-2", None),
            ("secret", None),
        ] {
            let found = check(
                std::slice::from_ref(&data),
                "directory",
                &root.join(directory),
            );
            assert_eq!(
                found.ok(),
                expected.map(|path| root.join(path)),
                "{directory}"
            );
        }
    }
}
