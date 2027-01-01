//! `PackService`: folders with songs, as they were published.

mod files;
pub(crate) mod originals;

pub use self::files::delete_files;
use self::originals::Planned;

use std::{collections::HashMap, path::Path};

use buffa_types::google::protobuf::Empty;
use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_core::{id, text::fold};
use grooverr_deadsync::series::{join, split};
use grooverr_proto::v1::{
    BatchCorrectPackSyncsRequest, BatchCorrectPackSyncsResponse, BatchRestorePacksRequest,
    BatchRestorePacksResponse, BatchUpdatePacksRequest, BatchUpdatePacksResponse,
    ConvertPackRequest, CorrectPackSyncRequest, DeletePackRequest, GetPackRequest, LevelCount,
    ListPacksRequest, ListPacksResponse, Pack, PackService, RestorePackRequest, StepsType, Sync,
    UpdatePackRequest, UploadPackBannerRequest, pack::View,
};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};

use crate::{
    app::{self, App},
    server::{
        batch::Mistakes,
        caller::Caller,
        error::{self, Children, Error},
        filter::{self, Field, Kind, List, Order, Table},
        functions::{self, publication_of_pack},
        mask,
        media::{self, MediaFile},
        page::Page,
        problems, row,
    },
};

const SONG_COUNT: &str = "(SELECT count(*) FROM song WHERE song.pack = pack.id)";

/// By all players together. A play of a course counts only for the course.
const PLAY_COUNT: &str = "(SELECT count(*) FROM score WHERE score.type = 'CHART' AND score.hash IN (SELECT substr(chart.path, length('charts/') + 1)
    FROM song JOIN steps ON steps.song = song.id JOIN chart ON chart.id = steps.chart WHERE song.pack = pack.id))";

const CORRECTED: &str =
    "(pack.corrected OR EXISTS (SELECT 1 FROM song WHERE song.pack = pack.id AND song.corrected))";

/// With the most songs first.
const STEPS_TYPE_COUNTS: &str = "(SELECT json_group_array(json_object('stepsType', steps_type, 'songCount', song_count)
        ORDER BY song_count DESC, steps_type)
    FROM (SELECT chart.steps_type, count(DISTINCT song.id) AS song_count FROM song
        JOIN steps ON steps.song = song.id JOIN chart ON chart.id = steps.chart WHERE song.pack = pack.id
        GROUP BY chart.steps_type))";

const LEVELS: &str = "(SELECT json_group_array(json_object(
        'stepsType', steps_type,
        'level', level,
        'chartCount', chart_count)
        ORDER BY level, steps_type)
    FROM (SELECT chart.steps_type AS steps_type, steps.level AS level, count(*) AS chart_count
        FROM song JOIN steps ON steps.song = song.id JOIN chart ON chart.id = steps.chart
        WHERE song.pack = pack.id
        GROUP BY chart.steps_type, steps.level))";

/// The event of a pack, by the longest name that fits (ADR-0038).
const EVENT_OF_PACK: &str = crate::event::event_of!("pack.slug");

/// The tags of the publication that is this pack (ADR-0037).
const PACK_TAGS: &str = concat!(
    "COALESCE((SELECT COALESCE(json_extract(publication.value, '$.tags'), '[]')
        FROM publication WHERE publication.path = ",
    publication_of_pack!(),
    "), '[]')"
);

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
            name: "play_count",
            sql: PLAY_COUNT,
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
        Field {
            name: "event",
            sql: EVENT_OF_PACK,
            kind: Kind::Path(Some(("event", "path"))),
        },
        Field {
            name: "tags",
            sql: PACK_TAGS,
            kind: Kind::Texts,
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
    ("play_count", PLAY_COUNT),
];

/// A pack as a refresh found it.
#[derive(Debug)]
pub struct OnDisk {
    /// What `Pack.ini` and the folders say.
    pub pack: Pack,
    /// Its folder, relative to the directory of the library.
    pub place: String,
    /// When the folder last changed.
    pub folder_time: String,
    /// When `Pack.ini` last changed, if there is one.
    pub ini_time: Option<String>,
    /// The banner, relative to the directory of the library.
    pub banner: Option<String>,
    /// The background, relative to the directory of the library.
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
        let view = match request.view.and_then(|view| view.as_known()) {
            Some(View::FULL) => View::FULL,
            _ => View::BASIC,
        };
        let page = Page::new(
            request.max_page_size,
            request.page_token.as_deref(),
            &[&filter, &order_by],
        )?;
        let read = move |conn: &Connection| list(conn, &caller, &filter, &order_by, &page, view);
        Response::ok(self.db.read(read).await?)
    }

    async fn update_pack(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, UpdatePackRequest>,
    ) -> ServiceResult<Pack> {
        let update = Update::new(request.to_owned_message());
        if let Err(why) = update.check_series() {
            return Err(error::invalid_field("pack.series_display_name", why).into());
        }
        let root = self.config.packs_dir.clone();
        let plan = move |conn: &Connection| {
            let (planned, _) = plan_updates(conn, &root, std::slice::from_ref(&update))?;
            Ok((vec![update.path], planned))
        };
        let packs = app::change_packs(self, Caller::of(&ctx).clone(), plan).await?;
        Response::ok(only(packs))
    }

    async fn batch_update_packs(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, BatchUpdatePacksRequest>,
    ) -> ServiceResult<BatchUpdatePacksResponse> {
        let request = request.to_owned_message();
        let updates = request.requests.into_iter().map(Update::new);
        let updates = updates.collect::<Vec<_>>();
        let root = self.config.packs_dir.clone();
        let packs = if request.validate_only.unwrap_or_default() {
            // It changes nothing, so it does not wait for a refresh.
            let preview = move |tx: &Transaction<'_>, _: &mut _| {
                check_updates(tx, &updates)?;
                let (_, corrected) = plan_updates(tx, &root, &updates)?;
                preview(tx, &updates, &corrected)
            };
            // Nor is it an activity of the person.
            self.db.write(&Caller::server(), preview).await?
        } else {
            let plan = move |conn: &Connection| {
                check_updates(conn, &updates)?;
                let (planned, _) = plan_updates(conn, &root, &updates)?;
                let paths = updates.into_iter().map(|update| update.path);
                Ok((paths.collect(), planned))
            };
            app::change_packs(self, Caller::of(&ctx).clone(), plan).await?
        };
        Response::ok(BatchUpdatePacksResponse {
            results: basic(packs),
            ..BatchUpdatePacksResponse::default()
        })
    }

    async fn upload_pack_banner(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, UploadPackBannerRequest>,
    ) -> ServiceResult<Pack> {
        let request = request.to_owned_message();
        let path = request.path.expect("required");
        let image = request.image.expect("required");
        let Some(extension) = image_extension(&image) else {
            let why = "It must be the content of a PNG or JPEG file.";
            return Err(error::invalid_field("image", why).into());
        };
        let root = self.config.packs_dir.clone();
        let plan = move |conn: &Connection| {
            let layout = originals::load_pack(conn, &root, &path)?;
            let planned = originals::plan_banner(&layout, image, extension)?;
            Ok((vec![path], planned))
        };
        let packs = app::change_packs(self, Caller::of(&ctx).clone(), plan).await?;
        Response::ok(only(packs))
    }

    async fn correct_pack_sync(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, CorrectPackSyncRequest>,
    ) -> ServiceResult<Pack> {
        let path = request.to_owned_message().path.expect("required");
        let root = self.config.packs_dir.clone();
        let plan = move |conn: &Connection| {
            let layout = originals::load_pack(conn, &root, &path)?;
            let planned = originals::plan_correct_packs(&[layout])?;
            Ok((vec![path], planned))
        };
        let packs = app::change_packs(self, Caller::of(&ctx).clone(), plan).await?;
        Response::ok(only(packs))
    }

    async fn batch_correct_pack_syncs(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, BatchCorrectPackSyncsRequest>,
    ) -> ServiceResult<BatchCorrectPackSyncsResponse> {
        let requests = request.to_owned_message().requests.into_iter();
        let paths = requests.map(|request| request.path.expect("required"));
        let paths = paths.collect::<Vec<_>>();
        let root = self.config.packs_dir.clone();
        let plan = move |conn: &Connection| {
            let mut mistakes = Mistakes::default();
            mistakes.add_missing_paths(conn, "pack", &paths)?;
            mistakes.check()?;
            let layouts = paths
                .iter()
                .map(|path| originals::load_pack(conn, &root, path));
            let layouts = layouts.collect::<Result<Vec<_>, _>>()?;
            let planned = originals::plan_correct_packs(&layouts)?;
            Ok((paths, planned))
        };
        let packs = app::change_packs(self, Caller::of(&ctx).clone(), plan).await?;
        Response::ok(BatchCorrectPackSyncsResponse {
            results: basic(packs),
            ..BatchCorrectPackSyncsResponse::default()
        })
    }

    async fn convert_pack(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, ConvertPackRequest>,
    ) -> ServiceResult<Pack> {
        let path = request.to_owned_message().path.expect("required");
        let root = self.config.packs_dir.clone();
        let plan = move |conn: &Connection| {
            let layout = originals::load_pack(conn, &root, &path)?;
            let planned = originals::plan_convert_pack(&layout)?;
            Ok((vec![path], planned))
        };
        let packs = app::change_packs(self, Caller::of(&ctx).clone(), plan).await?;
        Response::ok(only(packs))
    }

    async fn restore_pack(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, RestorePackRequest>,
    ) -> ServiceResult<Pack> {
        let request = request.to_owned_message();
        let path = request.path.expect("required");
        let force = request.force.unwrap_or_default();
        let root = self.config.packs_dir.clone();
        let plan = move |conn: &Connection| {
            let layout = originals::load_pack(conn, &root, &path)?;
            let planned = originals::plan_restore_packs(&[(layout, force)])?;
            Ok((vec![path], planned))
        };
        let packs = app::change_packs(self, Caller::of(&ctx).clone(), plan).await?;
        Response::ok(only(packs))
    }

    async fn batch_restore_packs(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, BatchRestorePacksRequest>,
    ) -> ServiceResult<BatchRestorePacksResponse> {
        let requests = request.to_owned_message().requests.into_iter();
        let (paths, forces) = requests
            .map(|request| {
                (
                    request.path.expect("required"),
                    request.force.unwrap_or_default(),
                )
            })
            .collect::<(Vec<_>, Vec<_>)>();
        let root = self.config.packs_dir.clone();
        let plan = move |conn: &Connection| {
            let mut mistakes = Mistakes::default();
            mistakes.add_missing_paths(conn, "pack", &paths)?;
            mistakes.check()?;
            let layouts = paths
                .iter()
                .zip(forces)
                .map(|(path, force)| Ok((originals::load_pack(conn, &root, path)?, force)));
            let layouts = layouts.collect::<Result<Vec<_>, Error>>()?;
            let planned = originals::plan_restore_packs(&layouts)?;
            Ok((paths, planned))
        };
        let packs = app::change_packs(self, Caller::of(&ctx).clone(), plan).await?;
        Response::ok(BatchRestorePacksResponse {
            results: basic(packs),
            ..BatchRestorePacksResponse::default()
        })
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
        delete_files(self, &files, &folder_name, None).await?;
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

/// What the name of an image ends with, by how its content starts. Nothing for a kind that we do not take.
fn image_extension(image: &[u8]) -> Option<&'static str> {
    if image.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if image.starts_with(b"\xff\xd8\xff") {
        Some("jpg")
    } else {
        None
    }
}

/// One `UpdatePack`, alone or in a batch.
struct Update {
    path: String,
    new: Pack,
    /// The fields of `new` to write.
    fields: Vec<String>,
}

impl Update {
    fn new(request: UpdatePackRequest) -> Self {
        let new = request.pack.into_option().expect("required");
        Self {
            path: request.path.expect("required"),
            fields: mask::fields(request.update_mask.as_option(), &new),
            new,
        }
    }

    /// Says why the name of the series is wrong.
    fn check_series(&self) -> Result<(), &'static str> {
        match &self.new.series_display_name {
            Some(name) if split(name).0.is_some() => Err(
                "It must not start with two digits and a space: that is the place in the order. Write the name only, and use \
                 OrderSeries for the order.",
            ),
            _ => Ok(()),
        }
    }

    fn has(&self, field: &str) -> bool {
        self.fields.iter().any(|name| name == field)
    }
}

/// Finds all that is wrong in a batch, so that one answer names it.
fn check_updates(conn: &Connection, updates: &[Update]) -> Result<(), Error> {
    let mut mistakes = Mistakes::default();
    mistakes.add_missing_paths(conn, "pack", updates.iter().map(|update| &update.path))?;
    for (place, update) in updates.iter().enumerate() {
        if let Err(why) = update.check_series() {
            mistakes.add(place, "pack.series_display_name", why);
        }
    }
    mistakes.check()
}

/// The answer of a method for one pack.
fn only(mut packs: Vec<Pack>) -> Pack {
    packs.pop().expect("one for each path")
}

/// The answer of a batch leaves out what is long, as a list does.
fn basic(mut packs: Vec<Pack>) -> Vec<Pack> {
    for pack in &mut packs {
        pack.view = Some(View::BASIC.into());
        pack.steps_type_counts.clear();
        pack.levels.clear();
    }
    packs
}

/// Plans all of them as one change. A pack that comes into a series with a place gets its number (ADR-0034). Says for each if its
/// `Pack.ini` then differs from the original, or nothing if it does not change.
fn plan_updates(
    conn: &Connection,
    root: &Path,
    updates: &[Update],
) -> Result<(Planned, Vec<Option<bool>>), Error> {
    let texts = series_texts(conn)?;
    let mut planned = Planned::new();
    let mut corrected = Vec::with_capacity(updates.len());
    for update in updates {
        let mut new = update.new.clone();
        if let Some(name) = &mut new.series_display_name
            && let Some(text) = texts.get(name)
        {
            name.clone_from(text);
        }
        let layout = originals::load_pack(conn, root, &update.path)?;
        let change = originals::append_update_pack(&mut planned, &layout, &new, &update.fields)?;
        corrected.push(change);
    }
    Ok((planned, corrected))
}

/// The packs as they are after the updates. It changes the index, reads them, and takes that back, so that all that follows from
/// a name is right too, such as the event.
fn preview(
    tx: &Transaction<'_>,
    updates: &[Update],
    corrected: &[Option<bool>],
) -> Result<Vec<Pack>, Error> {
    tx.execute_batch("SAVEPOINT preview")?;
    let mut packs = Vec::with_capacity(updates.len());
    for (update, corrected) in updates.iter().zip(corrected) {
        packs.push(preview_one(tx, update, *corrected)?);
    }
    tx.execute_batch("ROLLBACK TO preview; RELEASE preview")?;
    Ok(packs)
}

fn preview_one(conn: &Connection, update: &Update, corrected: Option<bool>) -> Result<Pack, Error> {
    let Update { path, new, .. } = update;
    let mut pack = get(conn, path)?;
    if update.has("display_name") {
        pack.display_name = new
            .display_name
            .clone()
            .or_else(|| pack.folder_name.clone());
    }
    if update.has("series_display_name") {
        let name = new.series_display_name.clone();
        pack.series_display_name = name.or_else(|| pack.series_folder_name.clone());
    }
    if update.has("sort_title") {
        pack.sort_title.clone_from(&new.sort_title);
    }
    if update.has("year") {
        pack.year = new.year;
    }
    // As the refresh reads it.
    let is_name = |title: &String| {
        Some(title) == pack.display_name.as_ref() || Some(title) == pack.folder_name.as_ref()
    };
    let sort_title = pack.sort_title.as_ref().filter(|title| !is_name(title));
    let series = pack
        .series_display_name
        .as_deref()
        .map(|name| split(name).1);
    let slug = id::from_name_alone(pack.display_name.as_deref().unwrap_or_default());
    let sql = "UPDATE pack SET display_name = ?2, series = ?3, series_display_name = ?4, sort_title = ?5, year = ?6, slug = ?7,
            corrected = ifnull(?8, corrected) WHERE path = ?1";
    conn.prepare_cached(sql)?.execute(params![
        path,
        pack.display_name,
        series.map(series_path),
        series,
        sort_title,
        pack.year,
        slug,
        corrected,
    ])?;
    get(conn, path)
}

fn series_path(name: &str) -> String {
    format!("series/{}", id::from_name(name))
}

/// What [`from_row`] reads. Only `FULL` has what is long.
fn columns(view: View) -> String {
    let (counts, levels) = match view {
        View::FULL => (STEPS_TYPE_COUNTS, LEVELS),
        _ => ("NULL", "NULL"),
    };
    let view = row::name(view);
    format!(
        "pack.*, {SONG_COUNT} AS song_count, {PLAY_COUNT} AS play_count, {CORRECTED} AS has_corrected, {EVENT_OF_PACK} AS event, {PACK_TAGS} AS tags,
            '{view}' AS view, {counts} AS steps_type_counts, {levels} AS levels"
    )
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
        view: row::value(row, "view")?,
        steps_type_counts: row::json(row, "steps_type_counts")?.unwrap_or_default(),
        levels: row::json::<Vec<LevelCount>>(row, "levels")?.unwrap_or_default(),
        incomplete: row.get("incomplete")?,
        page_url: row.get("page_url")?,
        banner_url: url("banner")?,
        background_url: url("background")?,
        problems: row::problems(row)?,
        event: row.get("event")?,
        tags: row::json(row, "tags")?.unwrap_or_default(),
        path: Some(path),
        play_count: row.get("play_count")?,
        ..Pack::default()
    })
}

/// The text of each series in a file, with the number of its place, by its name.
///
/// # Errors
///
/// If the database cannot be read.
pub fn series_texts(conn: &Connection) -> Result<HashMap<String, String>, Error> {
    let sql = "SELECT series_display_name, min(series_position) FROM pack
        WHERE series IS NOT NULL GROUP BY series_display_name";
    let mut series = conn.prepare_cached(sql)?;
    let series = series.query_map([], |row| {
        let name = row.get::<_, String>(0)?;
        let text = join(row.get(1)?, &name);
        Ok((name, text))
    })?;
    Ok(series.collect::<Result<_, _>>()?)
}

/// Reads one pack.
///
/// # Errors
///
/// `NOT_FOUND`.
pub fn get(conn: &Connection, path: &str) -> Result<Pack, Error> {
    let sql = format!(
        "SELECT {} FROM pack WHERE pack.path = ?",
        columns(View::FULL)
    );
    let mut pack = conn.prepare_cached(&sql)?;
    let pack = pack.query_row([path], from_row).optional()?;
    pack.ok_or_else(|| error::not_found(path))
}

/// Reads some packs, in this order.
///
/// # Errors
///
/// `NOT_FOUND`.
pub fn get_all(conn: &Connection, paths: &[String]) -> Result<Vec<Pack>, Error> {
    paths.iter().map(|path| get(conn, path)).collect()
}

/// The file for `/media/{path}/{kind}`, if there is one.
///
/// # Errors
///
/// If the database cannot be read.
pub fn media_file(
    conn: &Connection,
    root: &Path,
    path: &str,
    kind: &str,
) -> Result<Option<MediaFile>, Error> {
    let file = match kind {
        "banner" => "banner",
        "background" => "background",
        _ => return Ok(None),
    };
    media::find(
        conn,
        root,
        &format!("SELECT {file} FROM pack WHERE path = ?"),
        path,
    )
}

fn list(
    conn: &Connection,
    caller: &Caller,
    filter: &str,
    order_by: &str,
    page: &Page,
    view: View,
) -> Result<ListPacksResponse, Error> {
    let condition = filter::compile(conn, &TABLE, caller, Some(filter))?;
    let count = format!("SELECT count(*) FROM pack WHERE {}", condition.sql);
    let order = filter::order(Some(order_by), "display_name", ORDERS, "", "pack.path");
    let limit = page.limit();
    let sql = format!(
        "SELECT {} FROM pack WHERE {} ORDER BY {order} {limit}",
        columns(view),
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
    let (series_position, series_name) = match pack.series_display_name.as_deref().map(split) {
        Some((position, name)) => (position, Some(name)),
        None => (None, None),
    };
    let series = series_name.map(series_path);
    let update_time = found
        .ini_time
        .as_ref()
        .filter(|time| *time > &found.folder_time)
        .unwrap_or(&found.folder_time);
    let sql = "INSERT INTO pack (path, folder_name, place, folder_time, display_name, translit_title,
            sort_title, series_folder_name, series, series_display_name, year, sync, corrected, banner, background,
            problems, incomplete, page_url, create_time, update_time, series_position, folded_name, slug)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, NULL, NULL, ?4, ?17, ?18, ?19, ?20)
        ON CONFLICT (path) DO UPDATE SET place = ?3, folder_time = ?4, display_name = ?5,
            translit_title = ?6, sort_title = ?7, series_folder_name = ?8, series = ?9,
            series_display_name = ?10, year = ?11, sync = ?12, corrected = ?13, banner = ?14, background = ?15,
            problems = ?16, update_time = ?17, series_position = ?18, folded_name = ?19, slug = ?20";
    conn.prepare_cached(sql)?.execute(params![
        pack.path,
        pack.folder_name,
        found.place,
        found.folder_time,
        &display_name,
        pack.translit_title,
        pack.sort_title,
        pack.series_folder_name,
        series,
        series_name,
        pack.year,
        row::name(
            pack.sync
                .and_then(|sync| sync.as_known())
                .unwrap_or(Sync::SYNC_UNKNOWN)
        ),
        pack.corrected.unwrap_or_default(),
        found.banner,
        found.background,
        problems::to_json(&pack.problems)?,
        update_time,
        series_position,
        fold(&display_name),
        id::from_name_alone(&display_name),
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
            release = origin.release,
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
                WHEN song.sync_corrected THEN 'NULL_SYNC'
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
