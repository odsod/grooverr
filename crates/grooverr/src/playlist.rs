//! `PlaylistService`: lists of songs. The truth is in `<name>.txt`, which the game reads and a person can edit.
//!
//! It is the model of a resource in files: take the lock, read the file, change it, write it, and read it again into the
//! index. So the index never has what we meant to write, but what is there.

mod files;

use buffa_types::google::protobuf::Empty;
use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_core::playlist::{self, Line, song_line};
use grooverr_proto::v1::{
    AddPlaylistSongRequest, BatchAddPlaylistSongsRequest, BatchRemovePlaylistSongsRequest,
    CreatePlaylistRequest, DeletePlaylistRequest, GetPlaylistRequest, ListPlaylistsRequest,
    ListPlaylistsResponse, Playlist, PlaylistService, RemovePlaylistSongRequest,
    RenamePlaylistRequest, UpdatePlaylistRequest,
    playlist::{
        Section, View,
        section::{Entry, entry},
    },
};
use rusqlite::{Connection, OptionalExtension, Row, params_from_iter};

pub use self::files::read_files;
use crate::{
    app::App,
    player,
    server::{
        caller::Caller,
        created,
        error::{self, Error},
        filter::{self, Field, Kind, Table},
        functions,
        page::{self, Page},
        row,
        work::blocking,
    },
};

/// The most songs in one playlist.
const MAX_SONGS: usize = 2000;

const SONG_COUNT: &str =
    "(SELECT count(*) FROM playlist_entry WHERE playlist = playlist.id AND line IS NOT NULL)";

const FROM: &str = "FROM playlist LEFT JOIN player ON player.id = playlist.player
    LEFT JOIN created ON created.path = playlist.path";

const TABLE: Table = Table {
    fields: &[
        Field {
            name: "display_name",
            sql: "playlist.display_name",
            kind: Kind::Text,
        },
        Field {
            name: "song_count",
            sql: SONG_COUNT,
            kind: Kind::Number,
        },
        Field {
            name: "player",
            sql: "player.path",
            kind: Kind::Path(Some(("player", "path"))),
        },
    ],
    functions: functions::PLAYLIST,
    lists: &[],
};

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl PlaylistService for App {
    async fn get_playlist(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetPlaylistRequest>,
    ) -> ServiceResult<Playlist> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(self.db.read(move |conn| get(conn, &path)).await?)
    }

    async fn list_playlists(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, ListPlaylistsRequest>,
    ) -> ServiceResult<ListPlaylistsResponse> {
        let request = request.to_owned_message();
        let caller = Caller::of(&ctx).clone();
        let filter = request.filter.unwrap_or_default();
        let view = request.view.and_then(|view| view.as_known());
        let page = Page::new(
            request.max_page_size,
            request.page_token.as_deref(),
            &[&filter],
        )?;
        let read = move |conn: &Connection| list(conn, &caller, &filter, view, &page);
        Response::ok(self.db.read(read).await?)
    }

    async fn create_playlist(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, CreatePlaylistRequest>,
    ) -> ServiceResult<Playlist> {
        let playlist = request.to_owned_message().playlist;
        let playlist = playlist.into_option().expect("required");
        let name = check_name(playlist.display_name.as_deref())?;
        let files = self.files.lock().await;
        let everybody = self.config.playlists_dir.clone();
        let player = playlist.player.clone();
        let wanted = name.clone();
        let read = self.db.read(move |conn| {
            check_free(conn, &path_of(playlist.player.as_deref(), &wanted))?;
            let folder = match &playlist.player {
                Some(player) => Some(player::folder_of(conn, player)?),
                None => None,
            };
            Ok((folder, lines_of(conn, &playlist.sections)?))
        });
        let (player_folder, lines) = read.await?;
        let made = blocking(move || {
            let folder = files::folder(player_folder.as_deref(), &everybody)
                .map_err(|error| error::storage_failed(&everybody, &error))?;
            files::create(&files, &folder, player.as_deref(), &name, &lines)
        });
        let made = made.await?;
        let created = self.db.write(Caller::of(&ctx), move |tx, changes| {
            files::save(tx, &made)?;
            created::set(tx, &made.path)?;
            changes.create(&made.path, &made.name);
            get(tx, &made.path)
        });
        let created = created.await?;
        self.signals.projections.wake();
        Response::ok(created)
    }

    async fn update_playlist(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, UpdatePlaylistRequest>,
    ) -> ServiceResult<Playlist> {
        let request = request.to_owned_message();
        let path = request.path.expect("required");
        let playlist = request.playlist.into_option().expect("required");
        let sections = playlist.sections;
        let lines = self.db.read(move |conn| lines_of(conn, &sections)).await?;
        let change = move |old: &mut Vec<Line>| *old = lines;
        Response::ok(self.edit(&ctx, path, playlist.etag, change).await?)
    }

    async fn rename_playlist(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, RenamePlaylistRequest>,
    ) -> ServiceResult<Playlist> {
        let request = request.to_owned_message();
        let path = request.path.expect("required");
        let name = check_name(request.display_name.as_deref())?;
        let files = self.files.lock().await;
        let wanted = name.clone();
        let read = self.db.read(move |conn| {
            let old = files::known(conn, &path)?;
            if old.name != wanted {
                check_free(conn, &path_of(old.player.as_deref(), &wanted))?;
            }
            Ok(old)
        });
        let old = read.await?;
        let old_path = old.path.clone();
        let renamed = blocking(move || files::rename(&files, old, &name)).await?;
        let renamed = self.db.write(Caller::of(&ctx), move |tx, changes| {
            if renamed.path != old_path {
                files::set_name(tx, &old_path, &renamed)?;
                created::rename(tx, &old_path, &renamed.path)?;
                changes.update(
                    &renamed.path,
                    &renamed.name,
                    vec!["display_name".to_owned()],
                );
            }
            get(tx, &renamed.path)
        });
        let renamed = renamed.await?;
        self.signals.projections.wake();
        Response::ok(renamed)
    }

    async fn delete_playlist(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, DeletePlaylistRequest>,
    ) -> ServiceResult<Empty> {
        let path = request.to_owned_message().path.expect("required");
        let files = self.files.lock().await;
        let old = self.db.read(move |conn| files::known(conn, &path)).await?;
        let old = blocking(move || files::delete(&files, old)).await?;
        let deleted = self.db.write(Caller::of(&ctx), move |tx, changes| {
            files::forget(tx, &old.path)?;
            changes.delete(&old.path, &old.name);
            Ok(())
        });
        deleted.await?;
        self.signals.projections.wake();
        Response::ok(Empty::default())
    }

    async fn add_playlist_song(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, AddPlaylistSongRequest>,
    ) -> ServiceResult<Playlist> {
        let request = request.to_owned_message();
        let path = request.path.clone().expect("required");
        Response::ok(self.add_songs(&ctx, path, vec![request]).await?)
    }

    async fn batch_add_playlist_songs(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, BatchAddPlaylistSongsRequest>,
    ) -> ServiceResult<Playlist> {
        let request = request.to_owned_message();
        let path = request.path.expect("required");
        Response::ok(self.add_songs(&ctx, path, request.requests).await?)
    }

    async fn remove_playlist_song(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, RemovePlaylistSongRequest>,
    ) -> ServiceResult<Playlist> {
        let request = request.to_owned_message();
        let path = request.path.clone().expect("required");
        Response::ok(self.remove_songs(&ctx, path, vec![request]).await?)
    }

    async fn batch_remove_playlist_songs(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, BatchRemovePlaylistSongsRequest>,
    ) -> ServiceResult<Playlist> {
        let request = request.to_owned_message();
        let path = request.path.expect("required");
        Response::ok(self.remove_songs(&ctx, path, request.requests).await?)
    }
}

impl App {
    async fn add_songs(
        &self,
        ctx: &RequestContext,
        path: String,
        requests: Vec<AddPlaylistSongRequest>,
    ) -> Result<Playlist, Error> {
        let songs = self.db.read(move |conn| {
            let songs = requests.into_iter().map(|request| {
                let line = line_of(conn, &request.song.expect("required"))?;
                Ok((request.section.unwrap_or_default(), line))
            });
            songs.collect::<Result<Vec<_>, Error>>()
        });
        let songs = songs.await?;
        let change = move |lines: &mut Vec<Line>| {
            for (section, song) in &songs {
                playlist::add(lines, section.trim(), song);
            }
        };
        self.edit(ctx, path, None, change).await
    }

    async fn remove_songs(
        &self,
        ctx: &RequestContext,
        path: String,
        requests: Vec<RemovePlaylistSongRequest>,
    ) -> Result<Playlist, Error> {
        let songs = self.db.read(move |conn| {
            let songs = requests.into_iter();
            let songs = songs.map(|request| line_of(conn, &request.song.expect("required")));
            songs.collect::<Result<Vec<_>, Error>>()
        });
        let songs = songs.await?;
        let change = move |lines: &mut Vec<Line>| {
            for song in &songs {
                playlist::remove(lines, song);
            }
        };
        self.edit(ctx, path, None, change).await
    }

    /// Changes the lines of a playlist, as its file has them now. With an `etag`, only if nobody else has changed it.
    async fn edit(
        &self,
        ctx: &RequestContext,
        path: String,
        etag: Option<String>,
        change: impl FnOnce(&mut Vec<Line>) + Send + 'static,
    ) -> Result<Playlist, Error> {
        let files = self.files.lock().await;
        let known = self.db.read(move |conn| files::known(conn, &path)).await?;
        let known_etag = known.etag.clone();
        let current = blocking(move || files::read_again(&known)).await?;
        if etag.is_some_and(|etag| etag != current.etag) {
            let error = error::etag_mismatch(&current.path);
            if current.etag != known_etag {
                // Somebody changed the file a moment ago. The client must get that when it asks again.
                self.db
                    .write(&Caller::server(), move |tx, _| files::save(tx, &current))
                    .await?;
            }
            return Err(error);
        }
        let changed = blocking(move || {
            let mut lines = current.lines.clone();
            change(&mut lines);
            check_size(&lines)?;
            files::write(&files, current, &lines)
        });
        let changed = changed.await?;
        let updated = self.db.write(Caller::of(ctx), move |tx, changes| {
            if changed.etag != known_etag {
                files::save(tx, &changed)?;
                changes.update(&changed.path, &changed.name, vec!["sections".to_owned()]);
            }
            get(tx, &changed.path)
        });
        let updated = updated.await?;
        self.signals.projections.wake();
        Ok(updated)
    }
}

/// Without `sections`, as the view `BASIC`.
fn from_row(row: &Row<'_>) -> rusqlite::Result<Playlist> {
    Ok(Playlist {
        path: row.get("path")?,
        create_time: row::time(row, "create_time")?.into(),
        update_time: row::time(row, "update_time")?.into(),
        display_name: row.get("display_name")?,
        etag: row.get("etag")?,
        player: row.get("player_path")?,
        song_count: row.get("song_count")?,
        view: Some(View::BASIC.into()),
        ..Playlist::default()
    })
}

fn select() -> String {
    format!(
        "SELECT playlist.*, player.path AS player_path, created.create_time, {SONG_COUNT} AS song_count {FROM}"
    )
}

/// Reads one playlist, with its songs.
///
/// # Errors
///
/// `NOT_FOUND`.
pub fn get(conn: &Connection, path: &str) -> Result<Playlist, Error> {
    let sql = format!("{} WHERE playlist.path = ?", select());
    let playlist = conn.query_row(&sql, [path], from_row).optional()?;
    with_sections(conn, playlist.ok_or_else(|| error::not_found(path))?)
}

fn with_sections(conn: &Connection, playlist: Playlist) -> Result<Playlist, Error> {
    let sql = "SELECT entry.section, entry.line, song.path AS song, song.display_name
        FROM playlist JOIN playlist_entry entry ON entry.playlist = playlist.id
            LEFT JOIN song ON entry.song_folder = song.folder_name AND entry.pack_folder = song.pack_folder
        WHERE playlist.path = ? GROUP BY entry.position ORDER BY entry.position";
    let mut entries = conn.prepare_cached(sql)?;
    let mut entries = entries.query([&playlist.path])?;
    let mut sections = Vec::<Section>::new();
    while let Some(row) = entries.next()? {
        let heading = row.get::<_, Option<String>>("section")?;
        // Songs before the first heading are in a section without a name.
        if heading.is_some() || sections.is_empty() {
            sections.push(Section {
                display_name: heading.filter(|name| !name.is_empty()),
                ..Section::default()
            });
        }
        let Some(line) = row.get::<_, Option<String>>("line")? else {
            continue;
        };
        let line = match row.get("song")? {
            Some(song) => entry::Line::Song(song),
            None => entry::Line::UnresolvedSong(line),
        };
        let entry = Entry {
            display_name: row.get("display_name")?,
            line: Some(line),
            ..Entry::default()
        };
        let section = sections
            .last_mut()
            .expect("there is one before the first song");
        section.entries.push(entry);
    }
    Ok(Playlist {
        view: Some(View::FULL.into()),
        sections,
        ..playlist
    })
}

fn list(
    conn: &Connection,
    caller: &Caller,
    filter: &str,
    view: Option<View>,
    page: &Page,
) -> Result<ListPlaylistsResponse, Error> {
    let condition = filter::compile(conn, &TABLE, caller, Some(filter))?;
    let sql = format!("SELECT count(*) {FROM} WHERE {}", condition.sql);
    let total = conn.query_row(&sql, params_from_iter(&condition.values), |row| row.get(0))?;
    let sql = format!(
        "{} WHERE {} ORDER BY playlist.display_name COLLATE NOCASE, playlist.path LIMIT {} OFFSET {}",
        select(),
        condition.sql,
        page.size,
        page.offset
    );
    let mut playlists = conn.prepare(&sql)?;
    let playlists = playlists.query_map(params_from_iter(&condition.values), from_row)?;
    let results = playlists.map(|playlist| match view {
        Some(View::FULL) => with_sections(conn, playlist?),
        _ => Ok(playlist?),
    });
    Ok(ListPlaylistsResponse {
        results: results.collect::<Result<_, _>>()?,
        next_page_token: Some(page.next_token(total)),
        total_size: Some(page::total_size(total)),
        ..ListPlaylistsResponse::default()
    })
}

/// The name, as the game reads it from the name of the file.
fn check_name(name: Option<&str>) -> Result<String, Error> {
    // The most bytes that a file name can have on Linux, without what we put after it.
    const MAX_BYTES: usize = 200;
    let name = name.unwrap_or_default().trim();
    if name.is_empty() || name.len() > MAX_BYTES {
        let why = format!(
            "It must have 1 to {MAX_BYTES} bytes without the spaces around it, because it is the name of a file."
        );
        return Err(error::invalid_field("display_name", &why));
    }
    Ok(name.to_owned())
}

/// The path of the playlist with this name. Two players can have the same name for one.
fn path_of(player: Option<&str>, name: &str) -> String {
    let id = match player {
        Some(player) => grooverr_core::id::from_name_and(name, &format!("{player}/{name}")),
        None => grooverr_core::id::from_name(name),
    };
    format!("playlists/{id}")
}

fn check_free(conn: &Connection, path: &str) -> Result<(), Error> {
    let sql = "SELECT EXISTS (SELECT 1 FROM playlist WHERE path = ?)";
    if conn.query_row(sql, [path], |row| row.get(0))? {
        return Err(error::already_exists(path));
    }
    Ok(())
}

fn check_size(lines: &[Line]) -> Result<(), Error> {
    let songs = lines.iter().filter(|line| matches!(line, Line::Song(_)));
    if songs.count() > MAX_SONGS {
        let why = format!(
            "A playlist can have at most {MAX_SONGS} songs. Make a second one for the others."
        );
        return Err(error::invalid_field("sections", &why));
    }
    Ok(())
}

/// The lines of a file with these sections.
fn lines_of(conn: &Connection, sections: &[Section]) -> Result<Vec<Line>, Error> {
    let mut lines = Vec::new();
    for (place, section) in sections.iter().enumerate() {
        let name = section.display_name.as_deref().unwrap_or_default().trim();
        if place > 0 || !name.is_empty() {
            lines.push(Line::Section(name.to_owned()));
        }
        for entry in &section.entries {
            lines.push(Line::Song(match entry.line.as_ref().expect("required") {
                entry::Line::Song(song) => line_of(conn, song)?,
                entry::Line::UnresolvedSong(line) => line.trim().to_owned(),
            }));
        }
    }
    check_size(&lines)?;
    Ok(lines)
}

fn line_of(conn: &Connection, song: &str) -> Result<String, Error> {
    let sql = "SELECT pack_folder, folder_name FROM song WHERE path = ?";
    let line = conn.prepare_cached(sql)?.query_row([song], |row| {
        Ok(song_line(
            &row.get::<_, String>(0)?,
            &row.get::<_, String>(1)?,
        ))
    });
    line.optional()?.ok_or_else(|| error::not_found(song))
}
