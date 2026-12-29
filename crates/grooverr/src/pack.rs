//! `PackService`: folders with songs, as they were published.

mod files;

pub use self::files::remove_original;

use buffa_types::google::protobuf::Empty;
use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_core::{
    id,
    sync::{Statements, effective},
};
use grooverr_proto::v1::{
    DeletePackRequest, GetPackRequest, ListPacksRequest, ListPacksResponse, Pack, PackService,
    StepsType, Sync, UpdatePackRequest,
};
use rusqlite::{Connection, OptionalExtension, Row, params, params_from_iter};

use crate::{
    app::{self, App},
    server::{
        caller::Caller,
        database::Changes,
        error::{self, Children, Error},
        filter::{self, Field, Kind, Order, Table},
        functions, mask,
        media::{self, MediaFile},
        page::{self, Page},
        row, time,
    },
};

const SONG_COUNT: &str = "(SELECT count(*) FROM song WHERE song.pack = pack.id)";

const STEPS_TYPES: &str = "(SELECT json_group_array(DISTINCT chart.steps_type) FROM song
    JOIN steps ON steps.song = song.id JOIN chart ON chart.id = steps.chart WHERE song.pack = pack.id)";

const TABLE: Table = Table {
    fields: &[
        Field {
            name: "display_name",
            sql: "pack.display_name",
            kind: Kind::Text,
        },
        Field {
            name: "folder_name",
            sql: "pack.folder_name",
            kind: Kind::Text,
        },
        Field {
            name: "year",
            sql: "pack.year",
            kind: Kind::Number,
        },
        Field {
            name: "song_count",
            sql: SONG_COUNT,
            kind: Kind::Number,
        },
        Field {
            name: "create_time",
            sql: "pack.create_time",
            kind: Kind::Time,
        },
        Field {
            name: "published_sync",
            sql: "pack.published_sync",
            kind: Kind::Name(filter::names::<Sync>),
        },
        Field {
            name: "sync_choice",
            sql: "pack.sync_choice",
            kind: Kind::Name(filter::names::<Sync>),
        },
        Field {
            name: "series",
            sql: "pack.series",
            kind: Kind::Path(Some(("pack", "series"))),
        },
        Field {
            name: "steps_types",
            sql: STEPS_TYPES,
            kind: Kind::Texts,
        },
        Field {
            name: "steps_types.size()",
            sql: "(SELECT count(DISTINCT chart.steps_type) FROM song JOIN steps ON steps.song = song.id
                JOIN chart ON chart.id = steps.chart WHERE song.pack = pack.id)",
            kind: Kind::Number,
        },
        Field {
            name: "incomplete",
            sql: "pack.incomplete",
            kind: Kind::Flag,
        },
    ],
    functions: functions::PACK,
    lists: &[],
};

const ORDERS: &[Order] = &[
    ("display_name", "pack.display_name COLLATE NOCASE"),
    (
        "sort_title",
        "ifnull(pack.sort_title, pack.display_name) COLLATE NOCASE",
    ),
    ("year", "pack.year"),
    ("song_count", SONG_COUNT),
    ("create_time", "pack.create_time"),
];

/// A pack as a refresh found it.
#[derive(Debug)]
pub struct OnDisk {
    /// What `Pack.ini` and the folders say.
    pub pack: Pack,
    /// The path of the library.
    pub library: String,
    /// The folder, relative to that of the library.
    pub folder: String,
    /// When the folder last changed.
    pub folder_time: String,
    /// The banner, relative to the folder of the library.
    pub banner: Option<String>,
    /// The background, relative to the folder of the library.
    pub background: Option<String>,
}

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl PackService for App {
    async fn get_pack(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetPackRequest>,
    ) -> ServiceResult<Pack> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(self.db.read(move |conn| get(conn, &path)).await?)
    }

    async fn list_packs(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, ListPacksRequest>,
    ) -> ServiceResult<ListPacksResponse> {
        let request = request.to_owned_message();
        let caller = Caller::of(&ctx).clone();
        let filter = request.filter.unwrap_or_default();
        let order_by = request.order_by.unwrap_or_default();
        let page = Page::new(
            request.max_page_size,
            request.page_token.as_deref(),
            &[&filter, &order_by],
        )?;
        let read = move |conn: &Connection| list(conn, &caller, &filter, &order_by, &page);
        Response::ok(self.db.read(read).await?)
    }

    async fn update_pack(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, UpdatePackRequest>,
    ) -> ServiceResult<Pack> {
        let request = request.to_owned_message();
        let path = request.path.expect("required");
        let new = request.pack.into_option().expect("required");
        let fields = mask::fields(request.update_mask.as_option(), &new);
        let updated = self.db.write(Caller::of(&ctx), move |tx, changes| {
            update(tx, changes, &path, &new, &fields)
        });
        let (updated, changed) = updated.await?;
        if changed {
            self.signals.projections.wake();
        }
        Response::ok(updated)
    }

    async fn delete_pack(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, DeletePackRequest>,
    ) -> ServiceResult<Empty> {
        let request = request.to_owned_message();
        let path = request.path.expect("required");
        let force = request.force.unwrap_or_default();
        // A refresh that runs could bring the pack back for a moment.
        let _no_refresh = self.refreshing.lock().await;
        let files = self.files.lock().await;
        let wanted = path.clone();
        let pack = self.db.read(move |conn| get(conn, &wanted)).await?;
        let folder_name = pack.folder_name.unwrap_or_default();
        let song_count = usize::try_from(pack.song_count.unwrap_or_default()).unwrap_or(usize::MAX);
        if song_count > 0 && !force {
            let children = [Children {
                name: "songs",
                count: song_count,
            }];
            return Err(error::has_children(&path, &children).into());
        }
        remove_original(&self.db, &self.config, &files, &folder_name, None).await?;
        let deleted = self.db.write(Caller::of(&ctx), move |tx, changes| {
            let (pack, songs) = delete(tx, &path)?;
            changes.delete(&path, pack.display_name.as_deref().unwrap_or_default());
            for (song, name) in songs {
                changes.delete(&song, &name);
            }
            app::settle(tx)
        });
        deleted.await?;
        self.signals.refresh.wake();
        Response::ok(Empty::default())
    }
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<Pack> {
    let path = row.get::<_, String>("path")?;
    let url = |kind| -> rusqlite::Result<Option<String>> {
        let file = row.get::<_, Option<String>>(kind)?;
        Ok(file.map(|_| media::url(&path, kind)))
    };
    Ok(Pack {
        create_time: row::time(row, "create_time")?.into(),
        update_time: row::time(row, "update_time")?.into(),
        display_name: row.get("display_name")?,
        translit_title: row.get("translit_title")?,
        sort_title: row.get("sort_title")?,
        folder_name: row.get("folder_name")?,
        series: row.get("series")?,
        series_display_name: row.get("series_display_name")?,
        series_folder_name: row.get("series_folder_name")?,
        year: row.get("year")?,
        published_sync: row::value(row, "published_sync")?,
        sync_choice: row::value(row, "sync_choice")?,
        song_count: row.get("song_count")?,
        steps_types: row::values::<StepsType>(row, "steps_types")?,
        incomplete: row.get("incomplete")?,
        page_url: row.get("page_url")?,
        banner_url: url("banner")?,
        background_url: url("background")?,
        path: Some(path),
        ..Pack::default()
    })
}

/// Reads one pack.
///
/// # Errors
///
/// `NOT_FOUND`.
pub fn get(conn: &Connection, path: &str) -> Result<Pack, Error> {
    let sql = format!(
        "SELECT pack.*, {SONG_COUNT} AS song_count, {STEPS_TYPES} AS steps_types FROM pack WHERE pack.path = ?"
    );
    let pack = conn.query_row(&sql, [path], from_row).optional()?;
    pack.ok_or_else(|| error::not_found(path))
}

/// The file for `/media/{path}/{kind}`, if there is one.
///
/// # Errors
///
/// If the database cannot be read.
pub fn media_file(conn: &Connection, path: &str, kind: &str) -> Result<Option<MediaFile>, Error> {
    let file = match kind {
        "banner" => "pack.banner",
        "background" => "pack.background",
        _ => return Ok(None),
    };
    let sql = format!(
        "SELECT library.folder, {file} FROM pack JOIN library ON library.path = pack.library WHERE pack.path = ?"
    );
    let found = conn.query_row(&sql, [path], media::from_row).optional()?;
    Ok(found.flatten())
}

fn list(
    conn: &Connection,
    caller: &Caller,
    filter: &str,
    order_by: &str,
    page: &Page,
) -> Result<ListPacksResponse, Error> {
    let condition = filter::compile(conn, &TABLE, caller, Some(filter))?;
    let sql = format!("SELECT count(*) FROM pack WHERE {}", condition.sql);
    let total = conn.query_row(&sql, params_from_iter(&condition.values), |row| row.get(0))?;
    let order = filter::order(Some(order_by), "display_name", ORDERS, "", "pack.path");
    let sql = format!(
        "SELECT pack.*, {SONG_COUNT} AS song_count, {STEPS_TYPES} AS steps_types FROM pack WHERE {}
            ORDER BY {order} LIMIT {} OFFSET {}",
        condition.sql, page.size, page.offset
    );
    let mut packs = conn.prepare(&sql)?;
    let packs = packs.query_map(params_from_iter(&condition.values), from_row)?;
    Ok(ListPacksResponse {
        results: packs.collect::<Result<_, _>>()?,
        next_page_token: Some(page.next_token(total)),
        total_size: Some(page::total_size(total)),
        ..ListPacksResponse::default()
    })
}

/// Writes the corrections of a pack, then works out what counts for it and its songs.
///
/// # Errors
///
/// `NOT_FOUND`, or if the database cannot be written.
pub fn update(
    conn: &Connection,
    changes: &mut Changes,
    path: &str,
    new: &Pack,
    fields: &[String],
) -> Result<(Pack, bool), Error> {
    let old = get(conn, path)?;
    let folder = old.folder_name.as_deref().unwrap_or_default();
    let has = |name: &str| fields.iter().any(|field| field == name);
    let mut choices = choices(conn, path)?;
    let mut edit_changed = false;
    if has("display_name") {
        let next = new.display_name.clone();
        if old.display_name.as_deref().unwrap_or_default()
            != next.as_deref().unwrap_or(&choices.ini_display_name)
        {
            choices.display_name = next;
            edit_changed = true;
        }
    }
    if has("series_display_name") {
        let next = new.series_display_name.clone();
        if old.series_display_name.as_deref()
            != next.as_deref().or(choices.ini_series_name.as_deref())
        {
            choices.series_name = next;
            edit_changed = true;
        }
    }
    if has("year") && old.year != new.year.or(choices.ini_year) {
        choices.year = new.year;
        edit_changed = true;
    }
    let desired_sync = new.sync_choice.and_then(|sync| sync.as_known());
    let old_sync = old.sync_choice.and_then(|sync| sync.as_known());
    let sync_changed = has("sync_choice") && desired_sync != old_sync;
    if !edit_changed && !sync_changed {
        return Ok((old, false));
    }
    if edit_changed {
        if choices.display_name.is_none() && choices.series_name.is_none() && choices.year.is_none()
        {
            conn.execute("DELETE FROM pack_edit WHERE pack_folder = ?", [folder])?;
        } else {
            conn.execute(
                "INSERT INTO pack_edit (pack_folder, display_name, series_display_name, year, update_time)
                    VALUES (?, ?, ?, ?, ?) ON CONFLICT (pack_folder) DO UPDATE SET display_name = excluded.display_name,
                    series_display_name = excluded.series_display_name, year = excluded.year,
                    update_time = excluded.update_time",
                params![
                    folder,
                    choices.display_name,
                    choices.series_name,
                    choices.year,
                    time::now()
                ],
            )?;
        }
    }
    if sync_changed {
        match desired_sync {
            Some(sync) => {
                conn.execute(
                    "INSERT INTO sync_choice (pack_folder, song_folder, sync, update_time)
                        VALUES (?, NULL, ?, ?) ON CONFLICT DO UPDATE SET sync = excluded.sync,
                        update_time = excluded.update_time",
                    params![folder, row::name(sync), time::now()],
                )?;
            }
            None => {
                conn.execute(
                    "DELETE FROM sync_choice WHERE pack_folder = ? AND song_folder IS NULL",
                    [folder],
                )?;
            }
        }
    }
    apply_edits(conn, folder)?;
    let updated = get(conn, path)?;
    let mut written = Vec::new();
    if has("display_name") && old.display_name != updated.display_name {
        written.push("display_name".to_owned());
    }
    if has("series_display_name") && old.series_display_name != updated.series_display_name {
        written.push("series_display_name".to_owned());
    }
    if has("year") && old.year != updated.year {
        written.push("year".to_owned());
    }
    if has("sync_choice") && old.sync_choice != updated.sync_choice {
        written.push("sync_choice".to_owned());
    }
    changes.update(
        path,
        updated.display_name.as_deref().unwrap_or_default(),
        written,
    );
    Ok((updated, true))
}

struct Choices {
    ini_display_name: String,
    ini_series_name: Option<String>,
    ini_year: Option<i32>,
    display_name: Option<String>,
    series_name: Option<String>,
    year: Option<i32>,
}

fn choices(conn: &Connection, path: &str) -> Result<Choices, Error> {
    let sql = "SELECT pack.ini_display_name, pack.ini_series_display_name, pack.ini_year,
            pack_edit.display_name, pack_edit.series_display_name, pack_edit.year
        FROM pack LEFT JOIN pack_edit ON pack_edit.pack_folder = pack.folder_name WHERE pack.path = ?";
    Ok(conn.query_row(sql, [path], |row| {
        Ok(Choices {
            ini_display_name: row.get(0)?,
            ini_series_name: row.get(1)?,
            ini_year: row.get(2)?,
            display_name: row.get(3)?,
            series_name: row.get(4)?,
            year: row.get(5)?,
        })
    })?)
}

/// Takes a pack and its songs out of the index, and gives them for the `Activity`.
///
/// # Errors
///
/// `NOT_FOUND`, or if the database cannot be written.
pub fn delete(conn: &Connection, path: &str) -> Result<(Pack, Vec<(String, String)>), Error> {
    let pack = get(conn, path)?;
    let folder = pack.folder_name.clone().unwrap_or_default();
    let mut select = conn.prepare(
        "SELECT path, ifnull(display_name, path) FROM song WHERE pack_folder = ? ORDER BY path",
    )?;
    let songs = select.query_map([&folder], |row| Ok((row.get(0)?, row.get(1)?)))?;
    let songs = songs.collect::<Result<Vec<_>, _>>()?;
    conn.execute(
        "DELETE FROM song_text WHERE rowid IN (SELECT id FROM song WHERE pack_folder = ?)",
        [&folder],
    )?;
    conn.execute("DELETE FROM pack WHERE path = ?", [path])?;
    conn.execute("DELETE FROM sync_choice WHERE pack_folder = ?", [&folder])?;
    conn.execute("DELETE FROM pack_edit WHERE pack_folder = ?", [&folder])?;
    conn.execute("DELETE FROM origin WHERE pack_folder = ?", [&folder])?;
    Ok((pack, songs))
}

/// Takes out the packs without a song. Call it after songs came or went.
///
/// # Errors
///
/// If the database cannot be written.
pub fn settle(conn: &Connection) -> Result<(), Error> {
    let sql = "DELETE FROM pack WHERE id NOT IN (SELECT pack FROM song)";
    conn.execute(sql, [])?;
    Ok(())
}

/// Writes what the files say about a pack, new or changed. Call [`apply_edits`] after it.
///
/// # Errors
///
/// If the database cannot be written.
pub fn insert(conn: &Connection, found: &OnDisk) -> Result<(), Error> {
    let pack = &found.pack;
    let sync = pack.published_sync.and_then(|sync| sync.as_known());
    let sql = "INSERT INTO pack (path, folder_name, library, folder, folder_time, ini_display_name, ini_series_display_name,
            ini_year, translit_title, sort_title, series_folder_name, published_sync, banner, background, display_name,
            create_time, update_time)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?6, ?5, ?5)
        ON CONFLICT (path) DO UPDATE SET library = ?3, folder = ?4, folder_time = ?5, ini_display_name = ?6,
            ini_series_display_name = ?7, ini_year = ?8, translit_title = ?9, sort_title = ?10, series_folder_name = ?11,
            published_sync = ?12, banner = ?13, background = ?14";
    conn.prepare_cached(sql)?.execute(params![
        pack.path,
        pack.folder_name,
        found.library,
        found.folder,
        found.folder_time,
        pack.display_name,
        pack.series_display_name,
        pack.year,
        pack.translit_title,
        pack.sort_title,
        pack.series_folder_name,
        sync.map(row::name),
        found.banner,
        found.background,
    ])?;
    Ok(())
}

/// Works out what counts for a pack and its songs, from the files, the choices of users and what is known about the
/// download. The only place that does: call it after a change of any of these.
///
/// # Errors
///
/// If the database cannot be written.
pub fn apply_edits(conn: &Connection, folder_name: &str) -> Result<(), Error> {
    let sql = "SELECT ifnull(pack_edit.display_name, ini_display_name) AS display_name,
            ifnull(pack_edit.series_display_name, ini_series_display_name) AS series_display_name,
            ifnull(pack_edit.year, ini_year) AS year, sync_choice.sync AS sync_choice, origin.page_url,
            NOT origin.complete AS incomplete, ifnull(origin.create_time, folder_time) AS create_time,
            max(folder_time, ifnull(pack_edit.update_time, ''), ifnull(sync_choice.update_time, '')) AS update_time
        FROM pack LEFT JOIN pack_edit ON pack_edit.pack_folder = pack.folder_name
            LEFT JOIN sync_choice ON sync_choice.pack_folder = pack.folder_name AND sync_choice.song_folder IS NULL
            LEFT JOIN origin ON origin.pack_folder = pack.folder_name AND origin.song_folder IS NULL
        WHERE pack.folder_name = ?";
    let mut select = conn.prepare_cached(sql)?;
    let mut rows = select.query([folder_name])?;
    let Some(row) = rows.next()? else {
        return Ok(());
    };
    let series = row.get::<_, Option<String>>("series_display_name")?;
    let sql = "UPDATE pack SET display_name = ?, series = ?, series_display_name = ?, year = ?, sync_choice = ?, page_url = ?,
            incomplete = ?, create_time = ?, update_time = ?
        WHERE folder_name = ?";
    let display_name = row.get::<_, String>("display_name")?;
    conn.prepare_cached(sql)?.execute(params![
        display_name,
        series
            .as_deref()
            .map(|name| format!("series/{}", id::from_name(name))),
        series,
        row.get::<_, Option<i32>>("year")?,
        row.get::<_, Option<String>>("sync_choice")?,
        row.get::<_, Option<String>>("page_url")?,
        row.get::<_, Option<bool>>("incomplete")?,
        row.get::<_, String>("create_time")?,
        row.get::<_, String>("update_time")?,
        folder_name,
    ])?;
    let sql = "UPDATE song_text SET pack = ?1 WHERE pack <> ?1 AND rowid IN (SELECT id FROM song WHERE pack_folder = ?2)";
    conn.prepare_cached(sql)?
        .execute([&display_name, folder_name])?;
    apply_edits_to_songs(conn, folder_name)
}

fn apply_edits_to_songs(conn: &Connection, pack_folder: &str) -> Result<(), Error> {
    let sql = "SELECT song.id, song_choice.sync AS song_choice, pack.sync_choice AS pack_choice, pack.published_sync,
            ifnull(song_origin.sync, pack_origin.sync) AS indexer_sync,
            ifnull(song_origin.page_url, pack_origin.page_url) AS page_url,
            ifnull(ifnull(song_origin.create_time, pack_origin.create_time), song.folder_time) AS create_time,
            max(song.folder_time, song.simfile_time, ifnull(song_choice.update_time, '')) AS update_time
        FROM song JOIN pack ON pack.id = song.pack
            LEFT JOIN sync_choice song_choice
                ON song_choice.pack_folder = song.pack_folder AND song_choice.song_folder = song.folder_name
            LEFT JOIN origin song_origin
                ON song_origin.pack_folder = song.pack_folder AND song_origin.song_folder = song.folder_name
            LEFT JOIN origin pack_origin ON pack_origin.pack_folder = song.pack_folder AND pack_origin.song_folder IS NULL
        WHERE pack.folder_name = ?";
    let update = "UPDATE song SET sync = ?, sync_reason = ?, sync_choice = ?, page_url = ?, create_time = ?, update_time = ?
        WHERE id = ?";
    let mut update = conn.prepare_cached(update)?;
    let mut songs = conn.prepare_cached(sql)?;
    let mut songs = songs.query([pack_folder])?;
    while let Some(song) = songs.next()? {
        let sync = |column| -> rusqlite::Result<Option<Sync>> {
            Ok(row::value(song, column)?.and_then(|sync| sync.as_known()))
        };
        let (sync, reason) = effective(Statements {
            song_choice: sync("song_choice")?,
            pack_choice: sync("pack_choice")?,
            published: sync("published_sync")?,
            indexer: sync("indexer_sync")?,
        });
        update.execute(params![
            row::name(sync),
            row::name(reason),
            song.get::<_, Option<String>>("song_choice")?,
            song.get::<_, Option<String>>("page_url")?,
            song.get::<_, String>("create_time")?,
            song.get::<_, String>("update_time")?,
            song.get::<_, i64>("id")?,
        ])?;
    }
    Ok(())
}
