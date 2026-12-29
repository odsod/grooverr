//! `PackService`: folders with songs, as they were published.

mod files;
pub(crate) mod originals;

pub use self::files::delete_files;

use buffa_types::google::protobuf::Empty;
use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_core::id;
use grooverr_proto::v1::{
    CorrectPackSyncRequest, DeletePackRequest, GetPackRequest, ListPacksRequest, ListPacksResponse,
    Pack, PackService, RestorePackRequest, StepsType, Sync, UpdatePackRequest,
};
use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    app::{self, App},
    server::{
        caller::Caller,
        error::{self, Children, Error},
        filter::{self, Field, Kind, List, Order, Table},
        functions, mask,
        media::{self, MediaFile},
        page::Page,
        problems, row,
    },
};

const SONG_COUNT: &str = "(SELECT count(*) FROM song WHERE song.pack = pack.id)";

const CORRECTED: &str =
    "(pack.corrected OR EXISTS (SELECT 1 FROM song WHERE song.pack = pack.id AND song.corrected))";

/// With the most songs first.
const STEPS_TYPE_COUNTS: &str = "(SELECT json_group_array(json_object('stepsType', steps_type, 'songCount', song_count)
        ORDER BY song_count DESC, steps_type)
    FROM (SELECT chart.steps_type, count(DISTINCT song.id) AS song_count FROM song
        JOIN steps ON steps.song = song.id JOIN chart ON chart.id = steps.chart WHERE song.pack = pack.id
        GROUP BY chart.steps_type))";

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
            name: "sync",
            sql: "pack.sync",
            kind: Kind::Name(filter::names::<Sync>),
        },
        Field {
            name: "corrected",
            sql: CORRECTED,
            kind: Kind::Flag,
        },
        Field {
            name: "series",
            sql: "pack.series",
            kind: Kind::Path(Some(("pack", "series"))),
        },
        Field {
            name: "incomplete",
            sql: "pack.incomplete",
            kind: Kind::Flag,
        },
    ],
    functions: functions::PACK,
    lists: &[List {
        name: "steps_type_counts",
        sql: "EXISTS (SELECT 1 FROM (SELECT chart.steps_type, count(DISTINCT song.id) AS song_count FROM song
            JOIN steps ON steps.song = song.id JOIN chart ON chart.id = steps.chart WHERE song.pack = pack.id
            GROUP BY chart.steps_type) AS counted WHERE {})",
        fields: &[
            Field {
                name: "steps_type",
                sql: "counted.steps_type",
                kind: Kind::Name(filter::names::<StepsType>),
            },
            Field {
                name: "song_count",
                sql: "counted.song_count",
                kind: Kind::Number,
            },
        ],
    }],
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
    /// The path of the folder.
    pub folder: String,
    /// The place of the folder of the pack, relative to the directory of the folder.
    pub place: String,
    /// When the folder last changed.
    pub folder_time: String,
    /// When `Pack.ini` last changed, if there is one.
    pub ini_time: Option<String>,
    /// The path of the folder that has the banner, and the file relative to its directory. DeadSync takes the banner from any
    /// folder that has the pack.
    pub banner: Option<(String, String)>,
    /// The background, relative to the directory of the folder.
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
        let updated = crate::app::change(self, Caller::of(&ctx).clone(), move |conn| {
            let layout = originals::load_pack(conn, &path)?;
            let planned = originals::plan_update_pack(&layout, &new, &fields)?;
            Ok((path, planned))
        })
        .await?;
        Response::ok(updated)
    }

    async fn correct_pack_sync(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, CorrectPackSyncRequest>,
    ) -> ServiceResult<Pack> {
        let path = request.to_owned_message().path.expect("required");
        let updated = crate::app::change(self, Caller::of(&ctx).clone(), move |conn| {
            let layout = originals::load_pack(conn, &path)?;
            let planned = originals::plan_correct_pack(&layout)?;
            Ok((path, planned))
        })
        .await?;
        Response::ok(updated)
    }

    async fn restore_pack(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, RestorePackRequest>,
    ) -> ServiceResult<Pack> {
        let request = request.to_owned_message();
        let path = request.path.expect("required");
        let force = request.force.unwrap_or_default();
        let updated = crate::app::change(self, Caller::of(&ctx).clone(), move |conn| {
            let layout = originals::load_pack(conn, &path)?;
            let planned = originals::plan_restore_pack(&layout, force)?;
            Ok((path, planned))
        })
        .await?;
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
        delete_files(&self.db, &files, &folder_name, None).await?;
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
        sync: row::value(row, "sync")?,
        corrected: row.get("has_corrected")?,
        song_count: row.get("song_count")?,
        steps_type_counts: row::json(row, "steps_type_counts")?.unwrap_or_default(),
        incomplete: row.get("incomplete")?,
        page_url: row.get("page_url")?,
        banner_url: url("banner")?,
        background_url: url("background")?,
        problems: row::problems(row)?,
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
        "SELECT pack.*, {SONG_COUNT} AS song_count, {STEPS_TYPE_COUNTS} AS steps_type_counts, {CORRECTED} AS has_corrected FROM pack WHERE pack.path = ?"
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
    let (folder, file) = match kind {
        "banner" => ("pack.banner_folder", "pack.banner"),
        "background" => ("pack.folder", "pack.background"),
        _ => return Ok(None),
    };
    let sql = format!(
        "SELECT folder.directory, {file} FROM pack JOIN folder ON folder.path = {folder} WHERE pack.path = ?"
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
    let count = format!("SELECT count(*) FROM pack WHERE {}", condition.sql);
    let order = filter::order(Some(order_by), "display_name", ORDERS, "", "pack.path");
    let limit = page.limit();
    let sql = format!(
        "SELECT pack.*, {SONG_COUNT} AS song_count, {STEPS_TYPE_COUNTS} AS steps_type_counts, {CORRECTED} AS has_corrected FROM pack WHERE {}
            ORDER BY {order} {limit}",
        condition.sql
    );
    let found = page.read(conn, &count, &sql, &condition.values, from_row)?;
    Ok(ListPacksResponse {
        results: found.results,
        next_page_token: found.next_token,
        total_size: found.total_size,
        ..ListPacksResponse::default()
    })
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

/// Writes what the files say about a pack, new or changed. Call [`apply_origin_and_sync`] after it.
///
/// # Errors
///
/// If the database cannot be written.
pub fn insert(conn: &Connection, found: &OnDisk) -> Result<(), Error> {
    let pack = &found.pack;
    let display_name = pack
        .display_name
        .clone()
        .unwrap_or_else(|| pack.folder_name.clone().unwrap_or_default());
    let series = pack
        .series_display_name
        .as_deref()
        .map(|name| format!("series/{}", id::from_name(name)));
    let update_time = found
        .ini_time
        .as_ref()
        .filter(|time| *time > &found.folder_time)
        .unwrap_or(&found.folder_time);
    let sql = "INSERT INTO pack (path, folder_name, folder, place, folder_time, display_name, translit_title,
            sort_title, series_folder_name, series, series_display_name, year, sync, corrected, banner, background,
            problems, incomplete, page_url, create_time, update_time, banner_folder)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, NULL, NULL, ?5, ?18, ?19)
        ON CONFLICT (path) DO UPDATE SET folder = ?3, place = ?4, folder_time = ?5, display_name = ?6,
            translit_title = ?7, sort_title = ?8, series_folder_name = ?9, series = ?10,
            series_display_name = ?11, year = ?12, sync = ?13, corrected = ?14, banner = ?15, background = ?16,
            problems = ?17, update_time = ?18, banner_folder = ?19";
    conn.prepare_cached(sql)?.execute(params![
        pack.path,
        pack.folder_name,
        found.folder,
        found.place,
        found.folder_time,
        display_name,
        pack.translit_title,
        pack.sort_title,
        pack.series_folder_name,
        series,
        pack.series_display_name,
        pack.year,
        row::name(
            pack.sync
                .and_then(|sync| sync.as_known())
                .unwrap_or(Sync::SYNC_UNKNOWN)
        ),
        pack.corrected.unwrap_or_default(),
        found.banner.as_ref().map(|(_, file)| file),
        found.background,
        problems::to_json(&pack.problems)?,
        update_time,
        found.banner.as_ref().map(|(folder, _)| folder),
    ])?;
    let sql = "UPDATE song_text SET pack = ?1
        WHERE rowid IN (SELECT song.id FROM song JOIN pack ON pack.id = song.pack WHERE pack.path = ?2)";
    conn.prepare_cached(sql)?
        .execute(params![display_name, pack.path])?;
    Ok(())
}

/// Adds what comes from the download to a pack and its songs, and works out the sync of each song.
///
/// # Errors
///
/// If the database cannot be written.
pub fn apply_origin_and_sync(conn: &Connection, folder_name: &str) -> Result<(), Error> {
    let sql = "UPDATE pack SET
            page_url = origin.page_url,
            incomplete = NOT origin.complete,
            create_time = ifnull(origin.create_time, pack.folder_time)
        FROM (SELECT ?1 AS folder_name) asked
            LEFT JOIN origin
                ON origin.pack_folder = asked.folder_name AND origin.song_folder IS NULL
        WHERE pack.folder_name = asked.folder_name";
    conn.prepare_cached(sql)?.execute([folder_name])?;
    let sql = "UPDATE song SET
            page_url = coalesce(source.song_page_url, source.pack_page_url),
            create_time = coalesce(source.song_create_time, source.pack_create_time, source.folder_time),
            sync = CASE
                WHEN song.corrected THEN 'NULL_SYNC'
                WHEN source.pack_sync <> 'SYNC_UNKNOWN' THEN source.pack_sync
                WHEN coalesce(source.song_sync, source.pack_origin_sync) IS NOT NULL
                THEN coalesce(source.song_sync, source.pack_origin_sync)
                ELSE 'SYNC_UNKNOWN' END
        FROM (
            SELECT song.id AS id, song.folder_time AS folder_time, pack.sync AS pack_sync,
                pack_origin.page_url AS pack_page_url, pack_origin.create_time AS pack_create_time,
                pack_origin.sync AS pack_origin_sync,
                song_origin.page_url AS song_page_url, song_origin.create_time AS song_create_time,
                song_origin.sync AS song_sync
            FROM song JOIN pack ON pack.id = song.pack
                LEFT JOIN origin pack_origin
                    ON pack_origin.pack_folder = pack.folder_name AND pack_origin.song_folder IS NULL
                LEFT JOIN origin song_origin
                    ON song_origin.pack_folder = song.pack_folder
                        AND song_origin.song_folder = song.folder_name
            WHERE pack.folder_name = ?
        ) source
        WHERE song.id = source.id";
    conn.prepare_cached(sql)?.execute([folder_name])?;
    Ok(())
}
