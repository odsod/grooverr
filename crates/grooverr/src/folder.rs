//! `FolderService`: the folders with songs. The long work, to read them, is in [`refresh`].

pub mod refresh;
pub mod watch;

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use buffa_types::google::protobuf::Empty;
use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_core::id;
use grooverr_proto::v1::{
    CreateFolderRequest, DeleteFolderRequest, Folder, FolderService, GetFolderRequest,
    ListFoldersRequest, ListFoldersResponse, Problem, RefreshFolderRequest, folder::State,
};
use rusqlite::{Connection, OptionalExtension, Row};
use rustix::fs::{Access, access, statvfs};

use crate::{
    app::App,
    server::{
        caller::Caller,
        config::Config,
        database::Changes,
        error::{self, Error},
        page::Page,
        problems, row, time,
        work::blocking,
    },
};

const SELECT: &str = "SELECT folder.*, folder_state.* FROM folder
    LEFT JOIN folder_state ON folder_state.folder = folder.path";

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl FolderService for App {
    async fn get_folder(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetFolderRequest>,
    ) -> ServiceResult<Folder> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(self.db.read(move |conn| get(conn, &path)).await?)
    }

    async fn list_folders(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, ListFoldersRequest>,
    ) -> ServiceResult<ListFoldersResponse> {
        let request = request.to_owned_message();
        let page = Page::new(request.max_page_size, request.page_token.as_deref(), &[])?;
        Response::ok(self.db.read(move |conn| list(conn, &page)).await?)
    }

    async fn create_folder(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, CreateFolderRequest>,
    ) -> ServiceResult<Folder> {
        let folder = request.to_owned_message().folder;
        let directory = folder
            .into_option()
            .and_then(|folder| folder.directory)
            .expect("required");
        let existing = self.db.read(directories).await?;
        let config = Arc::clone(&self.config);
        let directory = blocking(move || {
            check_folder(&config, &existing, &directory)?;
            Ok(directory)
        });
        let directory = directory.await?;
        let created = self.db.write(Caller::of(&ctx), move |tx, changes| {
            insert(tx, changes, &directory)
        });
        let created = created.await?;
        self.signals.refresh.wake();
        Response::ok(created)
    }

    async fn refresh_folder(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, RefreshFolderRequest>,
    ) -> ServiceResult<Folder> {
        let path = request.to_owned_message().path.expect("required");
        let asked = self.db.write(Caller::of(&ctx), move |tx, _| {
            // Without a row, it is read for the first time soon.
            tx.execute(
                "UPDATE folder_state SET must_refresh = 1 WHERE folder = ?",
                [&path],
            )?;
            get(tx, &path)
        });
        let folder = asked.await?;
        self.signals.refresh.wake();
        Response::ok(folder)
    }

    async fn delete_folder(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, DeleteFolderRequest>,
    ) -> ServiceResult<Empty> {
        let path = request.to_owned_message().path.expect("required");
        self.db
            .write(Caller::of(&ctx), move |tx, changes| {
                delete(tx, changes, &path)
            })
            .await?;
        // It finds that the songs belong to no folder any more.
        self.signals.refresh.wake();
        Response::ok(Empty::default())
    }
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<Folder> {
    let directory = row.get::<_, String>("directory")?;
    let state = row::value::<State>(row, "state")?.and_then(|state| state.as_known());
    let must_refresh = row.get::<_, Option<bool>>("must_refresh")?;
    let refresh_time = row::time(row, "refresh_time")?;
    let state = match state {
        None => State::CREATING,
        Some(_) if must_refresh == Some(true) && refresh_time.is_none() => State::CREATING,
        Some(_) if must_refresh == Some(true) => State::UPDATING,
        Some(state) => state,
    };
    let problems = match state {
        State::FAILED => row::problems(row)?,
        _ => Vec::new(),
    };
    let count = |column| -> rusqlite::Result<Option<i32>> {
        Ok(Some(row.get::<_, Option<i32>>(column)?.unwrap_or_default()))
    };
    Ok(Folder {
        path: row.get("path")?,
        create_time: row::time(row, "create_time")?.into(),
        state: Some(state.into()),
        problems,
        writable: row.get("writable")?,
        pack_count: count("pack_count")?,
        song_count: count("song_count")?,
        pending_song_count: count("pending_song_count")?,
        refresh_time: refresh_time.into(),
        free_bytes: free_bytes(&directory),
        directory: Some(directory),
        ..Folder::default()
    })
}

/// What Grooverr can use, and not what only the system can.
fn free_bytes(directory: &str) -> Option<i64> {
    let disk = statvfs(directory).ok()?;
    i64::try_from(disk.f_bavail.saturating_mul(disk.f_frsize)).ok()
}

/// Reads one folder.
///
/// # Errors
///
/// `NOT_FOUND`.
pub fn get(conn: &Connection, path: &str) -> Result<Folder, Error> {
    let folder = conn
        .query_row(&format!("{SELECT} WHERE folder.path = ?"), [path], from_row)
        .optional()?;
    folder.ok_or_else(|| error::not_found(path))
}

fn list(conn: &Connection, page: &Page) -> Result<ListFoldersResponse, Error> {
    let count = "SELECT count(*) FROM folder";
    let limit = page.limit();
    let sql = format!("{SELECT} ORDER BY folder.create_time, folder.path {limit}");
    let found = page.read(conn, count, &sql, &[], from_row)?;
    Ok(ListFoldersResponse {
        results: found.results,
        next_page_token: found.next_token,
        total_size: found.total_size,
        ..ListFoldersResponse::default()
    })
}

/// The directories of all folders, in the order that they were added.
///
/// # Errors
///
/// If the database cannot be read.
pub fn directories(conn: &Connection) -> Result<Vec<String>, Error> {
    let mut directories =
        conn.prepare("SELECT directory FROM folder ORDER BY create_time, path")?;
    let directories = directories.query_map([], |row| row.get(0))?;
    Ok(directories.collect::<Result<_, _>>()?)
}

/// The directory of the first folder that can be written, or why there is none.
///
/// # Errors
///
/// If the database cannot be read.
pub async fn first_writable(app: &App) -> Result<Result<PathBuf, Problem>, Error> {
    let directories = app.db.read(directories).await?;
    blocking(move || {
        let mut all = directories.iter().map(Path::new);
        if let Some(directory) = all.find(|directory| access(*directory, Access::WRITE_OK).is_ok())
        {
            return Ok(Ok(directory.to_owned()));
        }
        let Some(first) = directories.first() else {
            let what = "are empty: add a folder that can be written";
            return Ok(Err(problems::storage_failed("folders", what)));
        };
        let what = "cannot be written, and there is no other folder that can be written";
        Ok(Err(problems::storage_failed(first, what)))
    })
    .await
}

/// If all folders were read at least one time. Before that, a song that is not in the index is not gone.
///
/// # Errors
///
/// If the database cannot be read.
pub fn are_read(conn: &Connection) -> Result<bool, Error> {
    let sql = "SELECT NOT EXISTS (SELECT 1 FROM folder LEFT JOIN folder_state ON folder_state.folder = folder.path
        WHERE ifnull(state, ?1) = ?1)";
    Ok(conn.query_row(sql, [row::name(State::CREATING)], |row| row.get(0))?)
}

/// A folder in another one would have its songs two times, or give what Grooverr writes back to it.
fn check_folder(config: &Config, directories: &[String], directory: &str) -> Result<(), Error> {
    let wrong = |why: &str| error::invalid_field("folder.directory", why);
    let real = fs::canonicalize(directory);
    let real = real.map_err(|error| {
        wrong(&format!(
            "The folder cannot be read: {error}. In a container, mount it first."
        ))
    })?;
    if let Err(error) = fs::read_dir(&real) {
        return Err(wrong(&format!("The folder cannot be read: {error}.")));
    }
    let ours = [
        &config.config_dir,
        &config.courses_dir,
        &config.playlists_dir,
        &config.profiles_dir,
    ];
    let others = directories.iter().map(Path::new);
    // The same directory again is another error.
    let others = others.filter(|other| *other != Path::new(directory));
    for other in others.chain(ours.map(PathBuf::as_path)) {
        // One that is not there now can come back.
        let other_real = fs::canonicalize(other).unwrap_or_else(|_| other.to_owned());
        if real.starts_with(&other_real) || other_real.starts_with(&real) {
            return Err(wrong(&format!(
                "It must not be in `{0}` or have it in it, because Grooverr uses `{0}` already.",
                other.display()
            )));
        }
    }
    Ok(())
}

/// The path is made from the directory, so the same directory is always the same folder.
fn insert(conn: &Connection, changes: &mut Changes, directory: &str) -> Result<Folder, Error> {
    let path = path_of(directory);
    let sql =
        "INSERT INTO folder (path, directory, create_time) VALUES (?, ?, ?) ON CONFLICT DO NOTHING";
    if conn.execute(sql, [&path, directory, &time::now()])? == 0 {
        return Err(error::already_exists(&path));
    }
    changes.create(&path, directory);
    get(conn, &path)
}

/// Adds `packs/` as the first folder of a new server, so that a person must not name a directory that is only in the
/// container. Whoever deleted it does not get it back: then there is a user.
///
/// # Errors
///
/// If the database cannot be written.
pub fn insert_first(conn: &Connection, directory: &str) -> Result<(), Error> {
    conn.execute(
        "INSERT INTO folder (path, directory, create_time) SELECT ?, ?, ?
            WHERE NOT EXISTS (SELECT 1 FROM folder) AND NOT EXISTS (SELECT 1 FROM user)",
        [&path_of(directory), directory, &time::now()],
    )?;
    Ok(())
}

fn path_of(directory: &str) -> String {
    let name = directory.rsplit('/').next().unwrap_or_default();
    format!("folders/{}", id::from_name_and(name, directory))
}

fn delete(conn: &Connection, changes: &mut Changes, path: &str) -> Result<(), Error> {
    let folder = get(conn, path)?;
    conn.execute("DELETE FROM folder WHERE path = ?", [path])?;
    conn.execute("DELETE FROM folder_state WHERE folder = ?", [path])?;
    changes.delete(path, folder.directory.as_deref().unwrap_or_default());
    Ok(())
}
