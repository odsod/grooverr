//! `SongFolderService`: the directories with packs (ADR-0055). The long work is in `library::refresh`.

mod detect;
pub(crate) mod misplaced;
pub(crate) mod space;

use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use buffa_types::google::protobuf::Empty;
use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_core::id;
use grooverr_proto::v1::{
    CreateSongFolderRequest, DeleteSongFolderRequest, DetectSongFoldersRequest,
    DetectSongFoldersResponse, GetSongFolderRequest, ListSongFoldersRequest,
    ListSongFoldersResponse, RefreshSongFolderRequest, SongFolder, SongFolderService,
    UpdateSongFolderRequest, problem::Reason, song_folder::State,
};
use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    app::{self, App},
    server::{
        caller::Caller,
        directory,
        error::{self, Error},
        files::{NotWritable, check_writable},
        mask,
        page::Page,
        position, problems, row, time,
        work::blocking,
    },
};

/// The field of a request with the directory.
const DIRECTORY: &str = "song_folder.directory";

const SELECT: &str = "SELECT song_folder.*, state.state, state.must_refresh, state.writable, state.refresh_time,
        ifnull(state.problems, '[]') AS problems, ifnull(state.pending_song_count, 0) AS pending_song_count,
        (SELECT count(*) FROM pack WHERE pack.song_folder = song_folder.path) AS pack_count,
        (SELECT count(*) FROM song JOIN pack ON pack.id = song.pack WHERE pack.song_folder = song_folder.path) AS song_count,
        -- Not known if that of one is not.
        (SELECT iif(count(*) = count(size_bytes), ifnull(sum(size_bytes), 0), NULL) FROM pack
            WHERE pack.song_folder = song_folder.path) AS size_bytes
    FROM song_folder LEFT JOIN song_folder_state state ON state.song_folder = song_folder.path";

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl SongFolderService for App {
    async fn get_song_folder(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetSongFolderRequest>,
    ) -> ServiceResult<SongFolder> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(self.db.read(move |conn| get(conn, &path)).await?)
    }

    async fn list_song_folders(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, ListSongFoldersRequest>,
    ) -> ServiceResult<ListSongFoldersResponse> {
        let request = request.to_owned_message();
        let page = Page::new(request.max_page_size, request.page_token.as_deref(), &[])?;
        Response::ok(self.db.read(move |conn| list(conn, &page)).await?)
    }

    async fn detect_song_folders(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, DetectSongFoldersRequest>,
    ) -> ServiceResult<DetectSongFoldersResponse> {
        let added = self.db.read(all).await?;
        let config = Arc::clone(&self.config);
        let found = blocking(move || Ok(detect::detect(&config, &added))).await?;
        Response::ok(found)
    }

    async fn create_song_folder(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, CreateSongFolderRequest>,
    ) -> ServiceResult<SongFolder> {
        let new = request.to_owned_message().song_folder;
        let new = new.into_option().expect("required");
        let own = self.config.own_dir.join("songs");
        let asked = new.directory.as_ref().map_or(own, PathBuf::from);
        let directory = self.check_directory(asked, None).await?;
        let data_dirs = self.config.data_dirs.clone();
        let created = self.db.write(Caller::of(&ctx), move |tx, changes| {
            let name = match new.display_name {
                Some(name) => {
                    check_name(tx, &name, None)?;
                    name
                }
                None => free_name(tx, &name_of(&data_dirs, &directory))?,
            };
            let path = free_path(tx, &name, &directory)?;
            let sql = "INSERT INTO song_folder (path, display_name, directory, position, create_time, update_time)
                SELECT ?1, ?2, ?3, count(*) + 1, ?4, ?4 FROM song_folder";
            tx.execute(sql, params![path, name, text(&directory), time::now()])?;
            if let Some(position) = new.position {
                position::move_to(tx, "song_folder", &path, position)?;
            }
            changes.create(&path, &name);
            get(tx, &path)
        });
        let created = created.await?;
        self.signals.refresh.wake();
        Response::ok(created)
    }

    async fn update_song_folder(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, UpdateSongFolderRequest>,
    ) -> ServiceResult<SongFolder> {
        let request = request.to_owned_message();
        let path = request.path.expect("required");
        let new = request.song_folder.into_option().expect("required");
        let named = mask::fields(request.update_mask.as_option(), &new);
        for (field, is_empty) in [
            ("directory", new.directory.is_none()),
            ("display_name", new.display_name.is_none()),
            ("position", new.position.is_none()),
        ] {
            if is_empty && named.iter().any(|name| name == field) {
                let field = format!("song_folder.{field}");
                return Err(error::invalid_field(&field, "It cannot be empty.").into());
            }
        }
        let wanted = path.clone();
        let old = self.db.read(move |conn| get(conn, &wanted)).await?;
        let is_named = |field: &str| named.iter().any(|name| name == field);
        let directory = new.directory.filter(|_| is_named("directory"));
        let directory = directory.filter(|new| Some(new) != old.directory.as_ref());
        let directory = match directory {
            Some(new) => Some(self.check_directory(new.into(), Some(&path)).await?),
            None => None,
        };
        let name = new.display_name.filter(|_| is_named("display_name"));
        let position = new.position.filter(|_| is_named("position"));
        // Nobody changes files of the old directory now.
        let _files = self.files.lock().await;
        let updated = self.db.write(Caller::of(&ctx), move |tx, changes| {
            let old = get(tx, &path)?;
            if let Some(name) = &name {
                check_name(tx, name, Some(&path))?;
                let sql = "UPDATE song_folder SET display_name = ? WHERE path = ?";
                tx.execute(sql, [name, &path])?;
            }
            if let Some(directory) = &directory {
                must_be_quiet(tx, &path)?;
                let sql = "UPDATE song_folder SET directory = ? WHERE path = ?";
                tx.execute(sql, [text(directory), path.clone()])?;
                // What is known is about the old one. The packs stay until the new one is read.
                tx.execute(
                    "DELETE FROM song_folder_state WHERE song_folder = ?",
                    [&path],
                )?;
            }
            if let Some(position) = position {
                position::move_to(tx, "song_folder", &path, position)?;
                settle(tx)?;
            }
            let new = get(tx, &path)?;
            let mut fields = Vec::new();
            for (field, is_same) in [
                ("display_name", old.display_name == new.display_name),
                ("directory", old.directory == new.directory),
                ("position", old.position == new.position),
            ] {
                if !is_same {
                    fields.push(field.to_owned());
                }
            }
            if fields.is_empty() {
                return Ok(new);
            }
            let sql = "UPDATE song_folder SET update_time = ? WHERE path = ?";
            tx.execute(sql, [&time::now(), &path])?;
            changes.update(
                &path,
                new.display_name.as_deref().unwrap_or_default(),
                fields,
            );
            get(tx, &path)
        });
        let updated = updated.await?;
        self.signals.refresh.wake();
        Response::ok(updated)
    }

    async fn delete_song_folder(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, DeleteSongFolderRequest>,
    ) -> ServiceResult<Empty> {
        let path = request.to_owned_message().path.expect("required");
        // Nobody changes files in it now.
        let _files = self.files.lock().await;
        let deleted = self.db.write(Caller::of(&ctx), move |tx, changes| {
            let old = get(tx, &path)?;
            must_be_quiet(tx, &path)?;
            let sql = "DELETE FROM song_text WHERE rowid IN (
                SELECT song.id FROM song JOIN pack ON pack.id = song.pack WHERE pack.song_folder = ?)";
            tx.execute(sql, [&path])?;
            tx.execute("DELETE FROM pack WHERE song_folder = ?", [&path])?;
            tx.execute("DELETE FROM song_folder_state WHERE song_folder = ?", [&path])?;
            tx.execute("DELETE FROM song_folder WHERE path = ?", [&path])?;
            position::close_gap(tx, "song_folder")?;
            problems::set(tx, &path, &[])?;
            app::settle(tx)?;
            changes.delete(&path, old.display_name.as_deref().unwrap_or_default());
            Ok(())
        });
        deleted.await?;
        // It stops to watch the directory.
        self.signals.refresh.wake();
        Response::ok(Empty::default())
    }

    async fn refresh_song_folder(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, RefreshSongFolderRequest>,
    ) -> ServiceResult<SongFolder> {
        let path = request.to_owned_message().path.expect("required");
        let asked = self.db.write(Caller::of(&ctx), move |tx, _| {
            // Without a row, it is read for the first time soon.
            let sql = "UPDATE song_folder_state SET must_refresh = 1 WHERE song_folder = ?";
            tx.execute(sql, [&path])?;
            get(tx, &path)
        });
        let song_folder = asked.await?;
        self.signals.refresh.wake();
        Response::ok(song_folder)
    }
}

impl App {
    /// Makes the directory of a song folder if it is not there, and gives it without links.
    async fn check_directory(
        &self,
        directory: PathBuf,
        own_path: Option<&str>,
    ) -> Result<PathBuf, Error> {
        let others = self.db.read(all).await?.into_iter();
        let others = others.filter(|other| other.path.as_deref() != own_path);
        let others = others.collect::<Vec<_>>();
        let data_dirs = self.config.data_dirs.clone();
        let own_dir = self.config.own_dir.clone();
        blocking(move || {
            if directory.starts_with(&own_dir) {
                // At the first start it is not there, and it can be one of the `data_dirs`.
                make(&own_dir)?;
            }
            let found = directory::check(&data_dirs, DIRECTORY, &directory)?;
            for other in &others {
                let there = Path::new(other.directory.as_deref().unwrap_or_default());
                let there = fs::canonicalize(there).unwrap_or_else(|_| there.to_owned());
                let path = other.path.as_deref().unwrap_or_default();
                if there == found {
                    return Err(error::already_exists(path));
                }
                if directory::overlap(&there, &found) {
                    let why = format!(
                        "One song folder cannot be inside another, and `{path}` has `{}`.",
                        there.display()
                    );
                    return Err(error::invalid_field(DIRECTORY, &why));
                }
            }
            make(&found)?;
            // As the person wrote it, because that is the path that they know.
            Ok(directory.components().collect())
        })
        .await
    }
}

fn make(directory: &Path) -> Result<(), Error> {
    let Err(cause) = fs::create_dir_all(directory) else {
        return Ok(());
    };
    let there = directory.ancestors().find(|above| above.exists());
    // Why it cannot be made is better said by the folder that it would be in.
    there.map_or(Ok(()), check_writable)?;
    Err(error::storage_failed(directory, &cause))
}

fn text(directory: &Path) -> String {
    directory.display().to_string()
}

/// A name for people, from the last two folders below the data: `deadsync songs` for `/data/deadsync/songs`.
fn name_of(data_dirs: &[PathBuf], directory: &Path) -> String {
    let mut below = data_dirs.iter().filter_map(|data| {
        let below = directory.strip_prefix(data).ok()?;
        (below != Path::new("")).then_some(below)
    });
    let names = below.next().unwrap_or(directory).iter();
    let names = names.map(|name| name.to_string_lossy().trim_start_matches('.').to_owned());
    let names = names.collect::<Vec<_>>();
    names[names.len().saturating_sub(2)..].join(" ")
}

/// Adds a number if another one has the name.
fn free_name(conn: &Connection, name: &str) -> Result<String, Error> {
    let mut free = name.to_owned();
    for number in 2.. {
        if of_name(conn, &free)?.is_none() {
            break;
        }
        free = format!("{name} {number}");
    }
    Ok(free)
}

fn check_name(conn: &Connection, name: &str, own_path: Option<&str>) -> Result<(), Error> {
    match of_name(conn, name)? {
        Some(other) if Some(other.as_str()) != own_path => Err(error::already_exists(&other)),
        _ => Ok(()),
    }
}

fn of_name(conn: &Connection, name: &str) -> Result<Option<String>, Error> {
    let sql = "SELECT path FROM song_folder WHERE display_name = ?";
    let path = conn.query_row(sql, [name], |row| row.get(0));
    Ok(path.optional()?)
}

/// Made from the name. One that had this name before can still have the path.
fn free_path(conn: &Connection, name: &str, directory: &Path) -> Result<String, Error> {
    let path = format!("song-folders/{}", id::from_name(name));
    let sql = "SELECT EXISTS (SELECT 1 FROM song_folder WHERE path = ?)";
    if conn.query_row(sql, [&path], |row| row.get(0))? {
        let id = id::from_name_and(name, &text(directory));
        return Ok(format!("song-folders/{id}"));
    }
    Ok(path)
}

/// `BUSY` while a download writes there, or will soon.
fn must_be_quiet(conn: &Connection, path: &str) -> Result<(), Error> {
    let sql = "SELECT EXISTS (SELECT 1 FROM download WHERE destination = ?
        AND state IN ('PENDING', 'DOWNLOADING', 'IMPORTING'))";
    if conn.query_row(sql, [path], |row| row.get(0))? {
        return Err(error::busy(Duration::from_secs(60)));
    }
    Ok(())
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<SongFolder> {
    let state = row::value::<State>(row, "state")?.and_then(|state| state.as_known());
    let refresh_time = row::time(row, "refresh_time")?;
    let must_refresh = row.get::<_, Option<bool>>("must_refresh")?;
    let state = match state {
        Some(state) if must_refresh != Some(true) => state,
        _ if refresh_time.is_none() => State::INITIALIZING,
        _ => State::UPDATING,
    };
    let mut problems = row::problems(row)?;
    if state != State::FAILED {
        // While it is read again, nobody knows if an older failure is still there.
        problems.retain(|problem| {
            let reason = problem.reason.and_then(|reason| reason.as_known());
            matches!(
                reason,
                Some(Reason::WRONG_DIRECTORY | Reason::STORAGE_LOW | Reason::NOT_WRITABLE)
            )
        });
    }
    let directory = row.get::<_, String>("directory")?;
    Ok(SongFolder {
        path: row.get("path")?,
        create_time: row::time(row, "create_time")?.into(),
        update_time: row::time(row, "update_time")?.into(),
        display_name: row.get("display_name")?,
        state: Some(state.into()),
        problems,
        free_bytes: space::free_bytes(Path::new(&directory)),
        directory: Some(directory),
        position: row.get("position")?,
        writable: row.get("writable")?,
        pack_count: row.get("pack_count")?,
        song_count: row.get("song_count")?,
        pending_song_count: row.get("pending_song_count")?,
        refresh_time: refresh_time.into(),
        size_bytes: row.get("size_bytes")?,
        ..SongFolder::default()
    })
}

/// Reads one song folder.
///
/// # Errors
///
/// `NOT_FOUND`.
pub fn get(conn: &Connection, path: &str) -> Result<SongFolder, Error> {
    let sql = format!("{SELECT} WHERE song_folder.path = ?");
    let song_folder = conn.query_row(&sql, [path], from_row).optional()?;
    song_folder.ok_or_else(|| error::not_found(path))
}

/// Reads all of them, by `position`.
///
/// # Errors
///
/// If the database cannot be read.
pub fn all(conn: &Connection) -> Result<Vec<SongFolder>, Error> {
    let mut statement = conn.prepare(&format!("{SELECT} ORDER BY song_folder.position"))?;
    let found = statement.query_map([], from_row)?;
    Ok(found.collect::<Result<_, _>>()?)
}

fn list(conn: &Connection, page: &Page) -> Result<ListSongFoldersResponse, Error> {
    let count = "SELECT count(*) FROM song_folder";
    let sql = format!("{SELECT} ORDER BY song_folder.position {}", page.limit());
    let found = page.read(conn, count, &sql, &[], from_row)?;
    Ok(ListSongFoldersResponse {
        results: found.results,
        next_page_token: found.next_token,
        total_size: found.total_size,
        ..ListSongFoldersResponse::default()
    })
}

/// The directory of a song folder.
///
/// # Errors
///
/// `NOT_FOUND`.
pub(crate) fn directory_of(conn: &Connection, path: &str) -> Result<PathBuf, Error> {
    let sql = "SELECT directory FROM song_folder WHERE path = ?";
    let directory = conn.query_row(sql, [path], |row| row.get::<_, String>(0));
    let directory = directory.optional()?;
    Ok(directory.ok_or_else(|| error::not_found(path))?.into())
}

/// The same, if files in it can be deleted now.
///
/// # Errors
///
/// `BLOCKED_BY_PROBLEM` if it is `FAILED`: its files can be on a disk that is not there now, and then they would come back.
pub(crate) fn directory_to_delete_in(conn: &Connection, path: &str) -> Result<PathBuf, Error> {
    let song_folder = get(conn, path)?;
    let is_failed = song_folder.state == Some(State::FAILED.into());
    let problem = song_folder.problems.into_iter().next();
    if let Some(problem) = problem.filter(|_| is_failed) {
        return Err(error::blocked_by_problem(problem));
    }
    Ok(song_folder.directory.unwrap_or_default().into())
}

/// The path and the directory of each, by `position`.
pub(crate) fn directories(conn: &Connection) -> Result<Vec<(String, PathBuf)>, Error> {
    let mut statement =
        conn.prepare("SELECT path, directory FROM song_folder ORDER BY position")?;
    let found =
        statement.query_map([], |row| Ok((row.get(0)?, row.get::<_, String>(1)?.into())))?;
    Ok(found.collect::<Result<_, _>>()?)
}

/// Where new songs go if nobody says it: the first one that is not read-only.
///
/// # Errors
///
/// `READ_ONLY` if all are, or `INVALID_FIELD` for `field` if there is none.
pub(crate) fn default_of(
    directories: Vec<(String, PathBuf)>,
    field: &str,
) -> Result<(String, PathBuf), Error> {
    let mut read_only = None;
    for (path, directory) in directories {
        match check_writable(&directory) {
            Err(why @ NotWritable::ReadOnly(_)) => read_only = read_only.or(Some(why)),
            // If it has a fault, the songs do not go somewhere else without a word.
            _ => return Ok((path, directory)),
        }
    }
    let none = "There is no song folder yet. Add one with CreateSongFolder.";
    Err(read_only.map_or_else(|| error::invalid_field(field, none), Error::from))
}

/// Says for each pack if it is the one that a playlist means. Call it after packs came or went, or the order changed.
///
/// # Errors
///
/// If the database cannot be written.
pub(crate) fn settle(conn: &Connection) -> Result<(), Error> {
    let sql = "UPDATE pack SET is_first = ranked.place = 1
        FROM (SELECT pack.id, row_number() OVER (
                PARTITION BY pack.folder_name COLLATE NOCASE ORDER BY song_folder.position) AS place
            FROM pack JOIN song_folder ON song_folder.path = pack.song_folder) ranked
        WHERE ranked.id = pack.id AND pack.is_first <> (ranked.place = 1)";
    conn.execute(sql, [])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_comes_from_the_directory() {
        let data = ["/data", "/home/ann/.itgmania"].map(PathBuf::from);
        for (directory, name) in [
            ("/data/deadsync/songs", "deadsync songs"),
            ("/data/songs", "songs"),
            ("/data/disks/one/Songs", "one Songs"),
            ("/home/ann/.itgmania/Songs", "Songs"),
            ("/home/ann/.itgmania", "ann itgmania"),
        ] {
            assert_eq!(name_of(&data, Path::new(directory)), name);
        }
    }
}
