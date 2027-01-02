//! Deletes the files that downloads do not need any more.

use std::{collections::HashSet, fs, io, path::Path};

use grooverr_proto::v1::download::{State, Type};
use rusqlite::params;

use super::{HALF_UPLOAD, UPLOADS, staging};
use crate::{
    app::App,
    server::{
        error::Error,
        files::{FilesLock, check_writable},
        row,
        work::blocking,
    },
    song_folder,
};

/// Deletes what downloads left in the hidden folders. The uploads that wait stay, and those that come now, but at the start nobody
/// sends one.
///
/// # Errors
///
/// If the database cannot be read.
pub async fn clean(app: &App, startup: bool) -> Result<(), Error> {
    let files = app.files.lock().await;
    let (directories, waiting) = app
        .db
        .read(|conn| {
            let mut uploads = conn.prepare(
                "SELECT source_file FROM download WHERE type = ? AND state <> ?
                    AND source_file IS NOT NULL",
            )?;
            let waiting = uploads
                .query_map(
                    params![row::name(Type::Upload), row::name(State::Succeeded)],
                    |row| row.get::<_, String>(0),
                )?
                .collect::<Result<HashSet<_>, _>>()?;
            Ok((song_folder::directories(conn)?, waiting))
        })
        .await?;
    blocking(move || {
        for (_, directory) in directories {
            // One that is read-only has nothing of ours.
            if check_writable(&directory).is_ok() {
                clean_one(&files, &staging(&directory), &waiting, startup);
            }
        }
        Ok(())
    })
    .await
}

fn clean_one(files: &FilesLock, hidden: &Path, waiting: &HashSet<String>, startup: bool) {
    let entries = match fs::read_dir(hidden) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return,
        Err(error) => {
            tracing::warn!(folder = %hidden.display(), %error, "cannot clean");
            return;
        }
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if entry.file_name() != UPLOADS {
            remove_path(files, &path);
            continue;
        }
        let mut kept = false;
        for entry in fs::read_dir(&path).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let needed = (!startup && name.starts_with(HALF_UPLOAD)) || waiting.contains(&name);
            if needed {
                kept = true;
            } else {
                remove_path(files, &entry.path());
            }
        }
        if !kept {
            let _: io::Result<()> = fs::remove_dir(&path);
        }
    }
    let _: io::Result<()> = fs::remove_dir(hidden);
}

fn remove_path(files: &FilesLock, path: &Path) {
    let Ok(about) = fs::symlink_metadata(path) else {
        return;
    };
    let removed = if about.is_dir() {
        files.remove_tree(path)
    } else {
        files.delete(path)
    };
    if let Err(error) = removed
        && error.kind() != io::ErrorKind::NotFound
    {
        tracing::warn!(path = %path.display(), %error, "cannot remove a temporary file");
    }
}
