//! `PackService`: folders with songs, as they were published.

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
    app::App,
    server::{
        caller::Caller,
        error::{self, Error},
        filter::{self, Field, Kind, Order, Table},
        functions, media,
        page::{self, Page},
        row,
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

    #[expect(clippy::unused_async_trait_impl, reason = "it is not built yet")]
    async fn update_pack(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, UpdatePackRequest>,
    ) -> ServiceResult<Pack> {
        Err(error::not_built())
    }

    #[expect(clippy::unused_async_trait_impl, reason = "it is not built yet")]
    async fn delete_pack(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, DeletePackRequest>,
    ) -> ServiceResult<Empty> {
        Err(error::not_built())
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

/// Writes what the files say about a pack, new or changed. Call [`apply_edits`] after it.
///
/// # Errors
///
/// If the database cannot be written.
pub fn insert(conn: &Connection, found: &OnDisk) -> Result<(), Error> {
    let pack = &found.pack;
    let sync = pack.published_sync.and_then(|sync| sync.as_known());
    let sql = "INSERT INTO pack (path, folder_name, library, folder, folder_time, ini_display_name, ini_series_display_name,
            ini_year, translit_title, sort_title, series_folder_name, published_sync, banner, display_name, create_time,
            update_time)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?6, ?5, ?5)
        ON CONFLICT (path) DO UPDATE SET library = ?3, folder = ?4, folder_time = ?5, ini_display_name = ?6,
            ini_series_display_name = ?7, ini_year = ?8, translit_title = ?9, sort_title = ?10, series_folder_name = ?11,
            published_sync = ?12, banner = ?13";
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
