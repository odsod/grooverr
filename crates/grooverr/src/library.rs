//! `LibraryService`: the folders with songs. The long work, to read them, is in [`refresh`].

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
    CreateLibraryRequest, DeleteLibraryRequest, GetLibraryRequest, Library, LibraryService,
    ListLibrariesRequest, ListLibrariesResponse, Problem, RefreshLibraryRequest, library::State,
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
        page::{self, Page},
        problems, row, time,
        work::blocking,
    },
};

const SELECT: &str = "SELECT library.*, library_state.* FROM library
    LEFT JOIN library_state ON library_state.library = library.path";

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl LibraryService for App {
    async fn get_library(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetLibraryRequest>,
    ) -> ServiceResult<Library> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(self.db.read(move |conn| get(conn, &path)).await?)
    }

    async fn list_libraries(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, ListLibrariesRequest>,
    ) -> ServiceResult<ListLibrariesResponse> {
        let request = request.to_owned_message();
        let page = Page::new(request.max_page_size, request.page_token.as_deref(), &[])?;
        Response::ok(self.db.read(move |conn| list(conn, &page)).await?)
    }

    async fn create_library(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, CreateLibraryRequest>,
    ) -> ServiceResult<Library> {
        let library = request.to_owned_message().library;
        let folder = library
            .into_option()
            .and_then(|library| library.folder)
            .expect("required");
        let libraries = self.db.read(folders).await?;
        let config = Arc::clone(&self.config);
        let folder = blocking(move || {
            check_folder(&config, &libraries, &folder)?;
            Ok(folder)
        });
        let folder = folder.await?;
        let created = self.db.write(Caller::of(&ctx), move |tx, changes| {
            insert(tx, changes, &folder)
        });
        let created = created.await?;
        self.signals.refresh.wake();
        Response::ok(created)
    }

    async fn refresh_library(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, RefreshLibraryRequest>,
    ) -> ServiceResult<Library> {
        let path = request.to_owned_message().path.expect("required");
        let asked = self.db.write(Caller::of(&ctx), move |tx, _| {
            // Without a row, it is read for the first time soon.
            tx.execute(
                "UPDATE library_state SET must_refresh = 1 WHERE library = ?",
                [&path],
            )?;
            get(tx, &path)
        });
        let library = asked.await?;
        self.signals.refresh.wake();
        Response::ok(library)
    }

    async fn delete_library(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, DeleteLibraryRequest>,
    ) -> ServiceResult<Empty> {
        let path = request.to_owned_message().path.expect("required");
        self.db
            .write(Caller::of(&ctx), move |tx, changes| {
                delete(tx, changes, &path)
            })
            .await?;
        // It finds that the songs belong to no library any more.
        self.signals.refresh.wake();
        Response::ok(Empty::default())
    }
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<Library> {
    let folder = row.get::<_, String>("folder")?;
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
    Ok(Library {
        path: row.get("path")?,
        create_time: row::time(row, "create_time")?.into(),
        state: Some(state.into()),
        problems,
        writable: row.get("writable")?,
        supports_hardlinks: row.get("supports_hardlinks")?,
        pack_count: count("pack_count")?,
        song_count: count("song_count")?,
        pending_song_count: count("pending_song_count")?,
        refresh_time: refresh_time.into(),
        free_bytes: free_bytes(&folder),
        folder: Some(folder),
        ..Library::default()
    })
}

/// What grooverr can use, and not what only the system can.
fn free_bytes(folder: &str) -> Option<i64> {
    let disk = statvfs(folder).ok()?;
    i64::try_from(disk.f_bavail.saturating_mul(disk.f_frsize)).ok()
}

/// Reads one library.
///
/// # Errors
///
/// `NOT_FOUND`.
pub fn get(conn: &Connection, path: &str) -> Result<Library, Error> {
    let library = conn
        .query_row(
            &format!("{SELECT} WHERE library.path = ?"),
            [path],
            from_row,
        )
        .optional()?;
    library.ok_or_else(|| error::not_found(path))
}

fn list(conn: &Connection, page: &Page) -> Result<ListLibrariesResponse, Error> {
    let total = conn.query_row("SELECT count(*) FROM library", [], |row| row.get(0))?;
    let sql = format!("{SELECT} ORDER BY library.create_time, library.path LIMIT ? OFFSET ?");
    let mut libraries = conn.prepare(&sql)?;
    let libraries = libraries.query_map([page.size, page.offset], from_row)?;
    Ok(ListLibrariesResponse {
        results: libraries.collect::<Result<_, _>>()?,
        next_page_token: Some(page.next_token(total)),
        total_size: Some(page::total_size(total)),
        ..ListLibrariesResponse::default()
    })
}

/// The folders of all libraries, in the order that they were added.
///
/// # Errors
///
/// If the database cannot be read.
pub fn folders(conn: &Connection) -> Result<Vec<String>, Error> {
    let mut folders = conn.prepare("SELECT folder FROM library ORDER BY create_time, path")?;
    let folders = folders.query_map([], |row| row.get(0))?;
    Ok(folders.collect::<Result<_, _>>()?)
}

/// The folder of the first library that can be written, or why there is none.
///
/// # Errors
///
/// If the database cannot be read.
pub async fn first_writable(app: &App) -> Result<Result<PathBuf, Problem>, Error> {
    let folders = app.db.read(folders).await?;
    blocking(move || {
        let mut all = folders.iter().map(Path::new);
        if let Some(folder) = all.find(|folder| access(*folder, Access::WRITE_OK).is_ok()) {
            return Ok(Ok(folder.to_owned()));
        }
        let Some(first) = folders.first() else {
            let what = "are empty: add a library folder that can be written";
            return Ok(Err(problems::storage_failed("libraries", what)));
        };
        let what = "cannot be written, and there is no other library that can be written";
        Ok(Err(problems::storage_failed(first, what)))
    })
    .await
}

/// If all libraries were read at least one time. Before that, a song that is not in the index is not gone.
///
/// # Errors
///
/// If the database cannot be read.
pub fn are_read(conn: &Connection) -> Result<bool, Error> {
    let sql = "SELECT NOT EXISTS (SELECT 1 FROM library LEFT JOIN library_state ON library_state.library = library.path
        WHERE ifnull(state, ?1) = ?1)";
    Ok(conn.query_row(sql, [row::name(State::CREATING)], |row| row.get(0))?)
}

/// A folder in another one would have its songs two times, or give what grooverr writes back to it.
fn check_folder(config: &Config, libraries: &[String], folder: &str) -> Result<(), Error> {
    let wrong = |why: &str| error::invalid_field("library.folder", why);
    let real = fs::canonicalize(folder);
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
        &config.projections_dir,
        &config.courses_dir,
        &config.playlists_dir,
        &config.profiles_dir,
    ];
    let others = libraries.iter().map(Path::new);
    // The same folder again is another error.
    let others = others.filter(|other| *other != Path::new(folder));
    for other in others.chain(ours.map(PathBuf::as_path)) {
        // One that is not there now can come back.
        let other_real = fs::canonicalize(other).unwrap_or_else(|_| other.to_owned());
        if real.starts_with(&other_real) || other_real.starts_with(&real) {
            return Err(wrong(&format!(
                "It must not be in `{0}` or have it in it, because grooverr uses `{0}` already.",
                other.display()
            )));
        }
    }
    Ok(())
}

/// The path is made from the folder, so the same folder is always the same library.
fn insert(conn: &Connection, changes: &mut Changes, folder: &str) -> Result<Library, Error> {
    let path = path_of(folder);
    let sql =
        "INSERT INTO library (path, folder, create_time) VALUES (?, ?, ?) ON CONFLICT DO NOTHING";
    if conn.execute(sql, [&path, folder, &time::now()])? == 0 {
        return Err(error::already_exists(&path));
    }
    changes.create(&path, folder);
    get(conn, &path)
}

/// Adds `packs/` as the first library of a new server, so that a person must not name a folder that is only in the
/// container. Whoever deleted it does not get it back: then there is a user.
///
/// # Errors
///
/// If the database cannot be written.
pub fn insert_first(conn: &Connection, folder: &str) -> Result<(), Error> {
    conn.execute(
        "INSERT INTO library (path, folder, create_time) SELECT ?, ?, ?
            WHERE NOT EXISTS (SELECT 1 FROM library) AND NOT EXISTS (SELECT 1 FROM user)",
        [&path_of(folder), folder, &time::now()],
    )?;
    Ok(())
}

fn path_of(folder: &str) -> String {
    let name = folder.rsplit('/').next().unwrap_or_default();
    format!("libraries/{}", id::from_name_and(name, folder))
}

fn delete(conn: &Connection, changes: &mut Changes, path: &str) -> Result<(), Error> {
    let library = get(conn, path)?;
    conn.execute("DELETE FROM library WHERE path = ?", [path])?;
    conn.execute("DELETE FROM library_state WHERE library = ?", [path])?;
    changes.delete(path, library.folder.as_deref().unwrap_or_default());
    Ok(())
}
