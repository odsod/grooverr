//! `SongService`: the songs of all packs, and what a filter can ask about them.

pub(crate) mod preview;

use std::path::{Path, PathBuf};

use buffa_types::google::protobuf::Empty;
use connectrpc::{RequestContext, Response, ServiceRequest, ServiceResult};
use grooverr_core::{copies, id, text::fold};
use grooverr_deadsync::song::SongMedia;
use grooverr_proto::v1::{
    BatchRestoreSongsRequest, BatchRestoreSongsResponse, BatchUpdateSongsRequest,
    BatchUpdateSongsResponse, ConvertSongRequest, DeleteSongRequest, Difficulty,
    GetSongPreviewRequest, GetSongRequest, ListSongsRequest, ListSongsResponse, RestoreSongRequest,
    Song, SongPreview, SongService, StepsType, UpdateSongRequest,
    problem::Reason,
    song::{AudioFormat, SimfileFormat, sync_measurement},
};
use rusqlite::{Connection, OptionalExtension, Row, params};

use crate::{
    app::{self, App},
    pack::{self, originals},
    server::{
        batch::Mistakes,
        caller::Caller,
        error::{self, Error},
        files::relative_in,
        filter::{self, Field, Kind, List, Order, Table},
        functions, mask,
        media::{self, MediaFile},
        page::Page,
        problems, row,
    },
    song_folder,
};

/// By all players together. A play of a course counts only for the course.
const PLAY_COUNT: &str = "(SELECT count(*) FROM play WHERE play.type = 'CHART' AND play.hash IN (SELECT substr(chart.path, length('charts/') + 1)
    FROM steps JOIN chart ON chart.id = steps.chart WHERE steps.song = song.id))";

const SELECT: &str =
    "SELECT song.*, pack.path AS pack_path, pack.display_name AS pack_display_name,
        (SELECT json_group_array(copy.path ORDER BY copy.path) FROM song copy
            WHERE copy.copies = song.copies AND copy.id <> song.id) AS copy_songs";

const FROM: &str = "FROM song JOIN pack ON pack.id = song.pack";

/// All numbers of a chart, for the filter of charts and of songs.
pub const STATS: &[Field] = &[
    Field {
        name: "stats.step_count",
        sql: "chart.stats ->> '$.stepCount'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.jump_count",
        sql: "chart.stats ->> '$.jumpCount'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.hand_count",
        sql: "chart.stats ->> '$.handCount'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.hold_count",
        sql: "chart.stats ->> '$.holdCount'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.roll_count",
        sql: "chart.stats ->> '$.rollCount'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.mine_count",
        sql: "chart.stats ->> '$.mineCount'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.lift_count",
        sql: "chart.stats ->> '$.liftCount'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.fake_count",
        sql: "chart.stats ->> '$.fakeCount'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.arrow_count",
        sql: "chart.stats ->> '$.arrowCount'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.mean_notes_per_second",
        sql: "chart.stats ->> '$.meanNotesPerSecond'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.peak_notes_per_second",
        sql: "chart.stats ->> '$.peakNotesPerSecond'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.measure_count",
        sql: "chart.stats ->> '$.measureCount'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.stream_measure_count",
        sql: "chart.stats ->> '$.streamMeasureCount'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.timed_stream_measure_count",
        sql: "chart.stats ->> '$.timedStreamMeasureCount'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.matrix_rating",
        sql: "chart.stats ->> '$.matrixRating'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.movement_rating",
        sql: "chart.stats ->> '$.movementRating'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.crossover_count",
        sql: "chart.stats ->> '$.crossoverCount'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.half_crossover_count",
        sql: "chart.stats ->> '$.halfCrossoverCount'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.full_crossover_count",
        sql: "chart.stats ->> '$.fullCrossoverCount'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.footswitch_count",
        sql: "chart.stats ->> '$.footswitchCount'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.up_footswitch_count",
        sql: "chart.stats ->> '$.upFootswitchCount'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.down_footswitch_count",
        sql: "chart.stats ->> '$.downFootswitchCount'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.sideswitch_count",
        sql: "chart.stats ->> '$.sideswitchCount'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.jack_count",
        sql: "chart.stats ->> '$.jackCount'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.bracket_count",
        sql: "chart.stats ->> '$.bracketCount'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.doublestep_count",
        sql: "chart.stats ->> '$.doublestepCount'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.patterns.anchor_count",
        sql: "chart.stats ->> '$.patterns.anchorCount'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.patterns.triangle_count",
        sql: "chart.stats ->> '$.patterns.triangleCount'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.patterns.box_count",
        sql: "chart.stats ->> '$.patterns.boxCount'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.patterns.tower_count",
        sql: "chart.stats ->> '$.patterns.towerCount'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.patterns.dorito_count",
        sql: "chart.stats ->> '$.patterns.doritoCount'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.patterns.hip_breaker_count",
        sql: "chart.stats ->> '$.patterns.hipBreakerCount'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.patterns.copter_count",
        sql: "chart.stats ->> '$.patterns.copterCount'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.patterns.spiral_count",
        sql: "chart.stats ->> '$.patterns.spiralCount'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.patterns.staircase_count",
        sql: "chart.stats ->> '$.patterns.staircaseCount'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.patterns.sweep_count",
        sql: "chart.stats ->> '$.patterns.sweepCount'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.patterns.candle_count",
        sql: "chart.stats ->> '$.patterns.candleCount'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.patterns.mono_count",
        sql: "chart.stats ->> '$.patterns.monoCount'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.hand_share",
        sql: "chart.stats ->> '$.handShare'",
        kind: Kind::Number,
    },
    Field {
        name: "stats.jump_share",
        sql: "chart.stats ->> '$.jumpShare'",
        kind: Kind::Number,
    },
];

/// The fields of one of the `steps`, without the numbers of its chart.
const STEPS: &[Field] = &[
    Field {
        name: "steps_type",
        sql: "chart.steps_type",
        kind: Kind::Name(filter::names::<StepsType>),
    },
    Field {
        name: "difficulty",
        sql: "steps.difficulty",
        kind: Kind::Name(filter::names::<Difficulty>),
    },
    Field {
        name: "level",
        sql: "steps.level",
        kind: Kind::Number,
    },
];

/// What a filter for songs supports.
pub const TABLE: Table = Table {
    fields: &[
        Field {
            name: "display_name",
            sql: "song.display_name",
            kind: Kind::Text,
        },
        Field {
            name: "folder_name",
            sql: "song.folder_name",
            kind: Kind::Text,
        },
        Field {
            name: "subtitle",
            sql: "song.subtitle",
            kind: Kind::Text,
        },
        Field {
            name: "artist",
            sql: "song.artist",
            kind: Kind::Text,
        },
        Field {
            name: "pack_display_name",
            sql: "pack.display_name",
            kind: Kind::Text,
        },
        Field {
            name: "genre",
            sql: "song.genre",
            kind: Kind::Text,
        },
        Field {
            name: "credit",
            sql: "song.credit",
            kind: Kind::Text,
        },
        Field {
            name: "origin",
            sql: "song.origin",
            kind: Kind::Text,
        },
        Field {
            name: "pack",
            sql: "pack.path",
            kind: Kind::Path(Some(("pack", "path"))),
        },
        Field {
            name: "length_seconds",
            sql: "song.length_seconds",
            kind: Kind::Number,
        },
        Field {
            name: "min_bpm",
            sql: "song.min_bpm",
            kind: Kind::Number,
        },
        Field {
            name: "max_bpm",
            sql: "song.max_bpm",
            kind: Kind::Number,
        },
        Field {
            name: "play_count",
            sql: PLAY_COUNT,
            kind: Kind::Number,
        },
        Field {
            name: "create_time",
            sql: "song.create_time",
            kind: Kind::Time,
        },
        Field {
            name: "audio_format",
            sql: "song.audio_format",
            kind: Kind::Name(filter::names::<AudioFormat>),
        },
        Field {
            name: "audio_bitrate_kbps",
            sql: "song.audio_bitrate_kbps",
            kind: Kind::Number,
        },
        Field {
            name: "simfile_format",
            sql: "song.simfile_format",
            kind: Kind::Name(filter::names::<SimfileFormat>),
        },
        Field {
            name: "sync_measurement.state",
            sql: "song.sync_measurement ->> '$.state'",
            kind: Kind::Name(filter::names::<sync_measurement::State>),
        },
        Field {
            name: "sync_measurement.bias_seconds",
            sql: "song.sync_measurement ->> '$.biasSeconds'",
            kind: Kind::Number,
        },
        Field {
            name: "sync_measurement.confidence",
            sql: "song.sync_measurement ->> '$.confidence'",
            kind: Kind::Number,
        },
        Field {
            name: "corrected",
            sql: "song.corrected",
            kind: Kind::Flag,
        },
        Field {
            name: "has_lua",
            sql: "song.has_lua",
            kind: Kind::Flag,
        },
        Field {
            name: "problems",
            sql: "song.problems",
            kind: Kind::Texts,
        },
    ],
    functions: functions::SONG,
    lists: &[
        List {
            name: "steps",
            sql: "song.id IN (SELECT steps.song FROM steps JOIN chart ON chart.id = steps.chart WHERE {})",
            fields: &filter::join::<{ STEPS.len() + STATS.len() }>(STEPS, STATS),
        },
        List {
            name: "problems",
            sql: "EXISTS (SELECT 1 FROM json_each(song.problems) problem WHERE {})",
            fields: &[Field {
                name: "reason",
                sql: "problem.value ->> '$.reason'",
                kind: Kind::Name(filter::names::<Reason>),
            }],
        },
    ],
};

const ORDERS: &[Order] = &[
    ("display_name", "song.display_name COLLATE NOCASE"),
    ("artist", "song.artist COLLATE NOCASE"),
    ("pack_display_name", "pack.display_name COLLATE NOCASE"),
    ("length_seconds", "song.length_seconds"),
    ("min_bpm", "song.min_bpm"),
    ("max_bpm", "song.max_bpm"),
    ("create_time", "song.create_time"),
    ("play_count", PLAY_COUNT),
    ("audio_bitrate_kbps", "song.audio_bitrate_kbps"),
];

/// A song as a refresh found it.
#[derive(Debug)]
pub struct OnDisk {
    /// The path of the song.
    pub path: String,
    /// The name of the folder of the pack.
    pub pack_folder: String,
    /// Its folder, relative to the directory of the song folder.
    pub place: String,
    /// The simfile, relative to the directory of the song folder.
    pub simfile: String,
    /// If Grooverr changed a simfile of the song, and has the original.
    pub corrected: bool,
    /// When the song is read again.
    pub version: Version,
}

/// If this is the same as before, a song is not read again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    /// The size of the simfile.
    pub simfile_size: i64,
    /// When the simfile last changed.
    pub simfile_time: String,
    /// When a file last came into the folder, or left it.
    pub folder_time: String,
    /// If an original is kept for its simfile.
    pub original: bool,
}

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl SongService for App {
    async fn get_song(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetSongRequest>,
    ) -> ServiceResult<Song> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(self.db.read(move |conn| get(conn, &path)).await?)
    }

    async fn list_songs(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, ListSongsRequest>,
    ) -> ServiceResult<ListSongsResponse> {
        let request = request.to_owned_message();
        let caller = Caller::of(&ctx).clone();
        let include_copies = request.include_copies.unwrap_or_default();
        let page = Page::new(
            request.max_page_size,
            request.page_token.as_deref(),
            &[
                request.parent.as_deref().unwrap_or_default(),
                request.filter.as_deref().unwrap_or_default(),
                request.order_by.as_deref().unwrap_or_default(),
                &include_copies.to_string(),
            ],
        )?;
        let read = move |conn: &Connection| list(conn, &caller, &request, &page);
        Response::ok(self.db.read(read).await?)
    }

    async fn update_song(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, UpdateSongRequest>,
    ) -> ServiceResult<Song> {
        let songs = update(self, &ctx, vec![request.to_owned_message()]).await?;
        Response::ok(only(songs))
    }

    async fn batch_update_songs(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, BatchUpdateSongsRequest>,
    ) -> ServiceResult<BatchUpdateSongsResponse> {
        let requests = request.to_owned_message().requests;
        let paths = requests
            .iter()
            .map(|request| request.path.clone().expect("required"));
        let paths = paths.collect::<Vec<_>>();
        let check = move |conn: &Connection| {
            let mut mistakes = Mistakes::default();
            mistakes.add_missing_paths(conn, "song", &paths)?;
            mistakes.check()
        };
        self.db.read(check).await?;
        let results = update(self, &ctx, requests).await?;
        Response::ok(BatchUpdateSongsResponse {
            results,
            ..BatchUpdateSongsResponse::default()
        })
    }

    async fn convert_song(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, ConvertSongRequest>,
    ) -> ServiceResult<Song> {
        let path = request.to_owned_message().path.expect("required");
        let songs = vec![path.clone()];
        let plan = move |conn: &Connection| {
            let layout = originals::load_song(conn, &path)?;
            let planned = originals::plan_convert_song(&layout)?;
            Ok(([layout.path].into(), planned))
        };
        let songs = app::change_songs(self, Caller::of(&ctx).clone(), songs, plan).await?;
        Response::ok(only(songs))
    }

    async fn restore_song(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, RestoreSongRequest>,
    ) -> ServiceResult<Song> {
        let request = request.to_owned_message();
        let path = request.path.expect("required");
        let force = request.force.unwrap_or_default();
        let songs = vec![path.clone()];
        let plan = move |conn: &Connection| {
            let layout = originals::load_song(conn, &path)?;
            let pack = layout.path.clone();
            let planned = originals::plan_restore_songs(&[(layout, force)])?;
            Ok(([pack].into(), planned))
        };
        let songs = app::change_songs(self, Caller::of(&ctx).clone(), songs, plan).await?;
        Response::ok(only(songs))
    }

    async fn batch_restore_songs(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, BatchRestoreSongsRequest>,
    ) -> ServiceResult<BatchRestoreSongsResponse> {
        let requests = request.to_owned_message().requests.into_iter();
        let (paths, forces) = requests
            .map(|request| {
                (
                    request.path.expect("required"),
                    request.force.unwrap_or_default(),
                )
            })
            .collect::<(Vec<_>, Vec<_>)>();
        let songs = paths.clone();
        let plan = move |conn: &Connection| {
            let mut mistakes = Mistakes::default();
            mistakes.add_missing_paths(conn, "song", &paths)?;
            mistakes.check()?;
            let layouts = paths
                .iter()
                .zip(forces)
                .map(|(path, force)| Ok((originals::load_song(conn, path)?, force)));
            let layouts = layouts.collect::<Result<Vec<_>, Error>>()?;
            let planned = originals::plan_restore_songs(&layouts)?;
            let packs = layouts.into_iter().map(|(layout, _)| layout.path);
            Ok((packs.collect(), planned))
        };
        let results = app::change_songs(self, Caller::of(&ctx).clone(), songs, plan).await?;
        Response::ok(BatchRestoreSongsResponse {
            results,
            ..BatchRestoreSongsResponse::default()
        })
    }

    async fn delete_song(
        &self,
        ctx: RequestContext,
        request: ServiceRequest<'_, DeleteSongRequest>,
    ) -> ServiceResult<Empty> {
        let path = request.to_owned_message().path.expect("required");
        // A refresh that runs could bring the song back for a moment.
        let _no_refresh = self.refreshing.lock().await;
        let files = self.files.lock().await;
        let wanted = path.clone();
        let found = self.db.read(move |conn| {
            let pack = id::parent(&wanted).unwrap_or_default();
            let folder = pack::get(conn, &pack)?.song_folder.unwrap_or_default();
            let root = song_folder::directory_to_delete_in(conn, &folder)?;
            Ok((root, folders(conn, &wanted)?))
        });
        let (root, (pack, song)) = found.await?;
        pack::delete_files(&files, root, &pack, Some(&song)).await?;
        let deleted = self.db.write(Caller::of(&ctx), move |tx, changes| {
            let song = remove(tx, &path)?;
            changes.delete(&path, song.display_name.as_deref().unwrap_or_default());
            app::settle(tx)
        });
        deleted.await?;
        self.signals.refresh.wake();
        Response::ok(Empty::default())
    }

    async fn get_song_preview(
        &self,
        _: RequestContext,
        request: ServiceRequest<'_, GetSongPreviewRequest>,
    ) -> ServiceResult<SongPreview> {
        let path = request.to_owned_message().path.expect("required");
        Response::ok(preview::get(self, path).await?)
    }
}

fn from_row(row: &Row<'_>) -> rusqlite::Result<Song> {
    let path = row.get::<_, String>("path")?;
    let url = |kind| -> rusqlite::Result<Option<String>> {
        let file = row.get::<_, Option<String>>(kind)?;
        Ok(file.map(|_| media::url(&path, kind)))
    };
    Ok(Song {
        create_time: row::time(row, "create_time")?.into(),
        update_time: row::time(row, "update_time")?.into(),
        display_name: row.get("display_name")?,
        problems: row::problems(row)?,
        folder_name: row.get("folder_name")?,
        subtitle: row.get("subtitle")?,
        artist: row.get("artist")?,
        translit_title: row.get("translit_title")?,
        translit_subtitle: row.get("translit_subtitle")?,
        translit_artist: row.get("translit_artist")?,
        genre: row.get("genre")?,
        credit: row.get("credit")?,
        origin: row.get("origin")?,
        pack: row.get("pack_path")?,
        pack_display_name: row.get("pack_display_name")?,
        length_seconds: row.get("length_seconds")?,
        min_bpm: row.get("min_bpm")?,
        max_bpm: row.get("max_bpm")?,
        display_bpm: row.get("display_bpm")?,
        offset_seconds: row.get("offset_seconds")?,
        has_lua: row.get("has_lua")?,
        copy_songs: row::json(row, "copy_songs")?.unwrap_or_default(),
        sync_measurement: row::json(row, "sync_measurement")?.into(),
        corrected: row.get("corrected")?,
        page_url: row.get("page_url")?,
        banner_url: url("banner")?,
        background_url: url("background")?,
        cdtitle_url: url("cdtitle")?,
        jacket_url: url("jacket")?,
        path: Some(path),
        play_count: row.get("play_count")?,
        audio_format: row::value(row, "audio_format")?,
        audio_bitrate_kbps: row.get("audio_bitrate_kbps")?,
        simfile_format: row::value(row, "simfile_format")?,
        ..Song::default()
    })
}

/// Writes new offsets, all as one change.
async fn update(
    app: &App,
    ctx: &RequestContext,
    requests: Vec<UpdateSongRequest>,
) -> Result<Vec<Song>, Error> {
    let mut paths = Vec::with_capacity(requests.len());
    let mut offsets = Vec::new();
    for request in requests {
        let (path, new) = (
            request.path.expect("required"),
            request.song.into_option().expect("required"),
        );
        if mask::fields(request.update_mask.as_option(), &new)
            .iter()
            .any(|field| field == "offset_seconds")
        {
            offsets.push((path.clone(), new.offset_seconds));
        }
        paths.push(path);
    }
    let wanted = paths.clone();
    let plan = move |conn: &Connection| {
        // Also those without a change must be there.
        for path in &wanted {
            get(conn, path)?;
        }
        let songs = offsets
            .into_iter()
            .map(|(path, offset)| Ok((originals::load_song(conn, &path)?, offset)));
        let songs = songs.collect::<Result<Vec<_>, Error>>()?;
        let planned = originals::plan_offsets(&songs)?;
        let packs = songs.into_iter().map(|(layout, _)| layout.path);
        Ok((packs.collect(), planned))
    };
    app::change_songs(app, Caller::of(ctx).clone(), paths, plan).await
}

/// The answer of a method for one song.
fn only(mut songs: Vec<Song>) -> Song {
    songs.pop().expect("one for each path")
}

/// Reads one song.
///
/// # Errors
///
/// `NOT_FOUND`.
pub fn get(conn: &Connection, path: &str) -> Result<Song, Error> {
    let song = conn
        .query_row(
            &format!("{SELECT}, {PLAY_COUNT} AS play_count {FROM} WHERE song.path = ?"),
            [path],
            from_row,
        )
        .optional()?;
    song.ok_or_else(|| error::not_found(path))
}

/// The file for `/media/{path}/{kind}`, if there is one.
///
/// # Errors
///
/// If the database cannot be read.
pub fn media_file(conn: &Connection, path: &str, kind: &str) -> Result<Option<MediaFile>, Error> {
    let file = match kind {
        "audio" => "music",
        "banner" => "banner",
        "background" => "background",
        "cdtitle" => "cdtitle",
        "jacket" => "jacket",
        _ => return Ok(None),
    };
    let sql = format!(
        "SELECT song_folder.directory, song.{file} FROM song JOIN pack ON pack.id = song.pack JOIN song_folder ON song_folder.path = pack.song_folder
            WHERE song.path = ?"
    );
    media::find(conn, &sql, [path])
}

fn list(
    conn: &Connection,
    caller: &Caller,
    request: &ListSongsRequest,
    page: &Page,
) -> Result<ListSongsResponse, Error> {
    let parent = request.parent.as_deref().expect("required");
    let mut values = Vec::new();
    let in_parent = if parent == "packs/-" {
        "TRUE"
    } else {
        pack::get(conn, parent)?;
        values.push(parent.to_owned().into());
        "pack.path = ?"
    };
    let condition = filter::compile(conn, &TABLE, caller, request.filter.as_deref())?;
    values.extend(condition.values.iter().cloned());
    // The first that fits stands for its copies, so what is shown always fits the filter itself.
    let group = if request.include_copies.unwrap_or_default() {
        "song.id"
    } else {
        "song.copies"
    };
    let found = format!(
        "SELECT min(song.path) AS path FROM song JOIN pack ON pack.id = song.pack WHERE {in_parent} AND {} GROUP BY {group}",
        condition.sql
    );
    let count = format!("SELECT count(*) FROM ({found})");
    let shuffled = format!("shuffle(song.id, {})", page.seed);
    let order_by = request.order_by.as_deref();
    let usual = filter::order(order_by, "display_name", ORDERS, &shuffled, "song.path");
    let (order, order_values) = condition.best_first(order_by, usual);
    let limit = page.limit();
    let sql = format!(
        // Only the IDs are sorted, and not all of each row: else the last pages of a long list are slow.
        "{SELECT}, {PLAY_COUNT} AS play_count {FROM} WHERE song.id IN (SELECT song.id FROM song JOIN pack ON pack.id = song.pack WHERE song.path IN ({found})
            ORDER BY {order} {limit}) ORDER BY {order}"
    );
    let found = page.read_ordered(conn, &count, &sql, &values, &order_values, from_row)?;
    Ok(ListSongsResponse {
        results: found.results,
        next_page_token: found.next_token,
        total_size: found.total_size,
        ..ListSongsResponse::default()
    })
}

/// Writes a song that was read, in place of the older one, and gives its row. The charts,
/// [`pack::apply_origin`], [`write_text`] and [`settle`] come after it.
///
/// # Errors
///
/// If the database cannot be written.
pub fn insert(
    conn: &Connection,
    root: &Path,
    found: &OnDisk,
    song: &Song,
    media: &SongMedia,
) -> Result<i64, Error> {
    delete(conn, &found.path)?;
    // A simfile from the web can name any file of the server. One outside of its song folder, `root`, is not ours to show.
    let file = |file: &Option<PathBuf>| -> Option<String> { relative_in(root, file.as_ref()?) };
    let music = file(&media.music);
    let format = song.audio_format.and_then(|value| value.as_known());
    let videos = media.videos.iter();
    let videos = videos.filter_map(|video| video.file.file_name()?.to_str());
    let videos = videos.collect::<Vec<_>>();
    let sql = "INSERT INTO song (path, pack, pack_folder, folder_name, place, simfile, simfile_size, simfile_time,
            folder_time, display_name, subtitle, artist, translit_title, translit_subtitle, translit_artist, genre, credit,
            origin, length_seconds, min_bpm, max_bpm, display_bpm, offset_seconds, has_lua, problems, music, banner,
            background, cdtitle, jacket, sample_start_seconds, sample_length_seconds, corrected, original, copies, create_time,
            update_time, audio_format, audio_bitrate_kbps, videos, video_bytes)
        SELECT ?1, pack.id, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22,
            ?23, ?24, ?25, ?26, ?27, ?28, ?29, ?30, ?31, ?32, ?33, 0, ?8, max(?8, ?7), ?34, ?35, ?36, ?37
        FROM pack WHERE pack.path = ?38";
    conn.prepare_cached(sql)?.execute(params![
        found.path,
        found.pack_folder,
        song.folder_name,
        found.place,
        found.simfile,
        found.version.simfile_size,
        found.version.simfile_time,
        found.version.folder_time,
        song.display_name,
        song.subtitle,
        song.artist,
        song.translit_title,
        song.translit_subtitle,
        song.translit_artist,
        song.genre,
        song.credit,
        song.origin,
        song.length_seconds,
        song.min_bpm,
        song.max_bpm,
        song.display_bpm,
        song.offset_seconds,
        song.has_lua,
        problems::to_json(&song.problems)?,
        music,
        file(&media.banner),
        file(&media.background),
        file(&media.cdtitle),
        file(&media.jacket),
        media.sample_start_seconds,
        media.sample_length_seconds,
        found.corrected,
        found.version.original,
        // What a file outside of the song folder is, is not ours to say.
        music.as_ref().and(format).map(row::name),
        music.as_ref().and(song.audio_bitrate_kbps),
        serde_json::json!(videos).to_string(),
        media
            .videos
            .iter()
            .map(|video| video.bytes)
            .sum::<u64>()
            .cast_signed(),
        id::parent(&found.path),
    ])?;
    let id = conn.last_insert_rowid();
    // Until the copies are known, it is alone.
    conn.prepare_cached("UPDATE song SET copies = id WHERE id = ?")?
        .execute([id])?;
    Ok(id)
}

/// Writes the text that `search()` looks in. Call it after the charts of the song are written.
///
/// # Errors
///
/// If the database cannot be written.
pub fn write_text(conn: &Connection, id: i64) -> Result<(), Error> {
    let sql = "INSERT INTO song_text (rowid, titles, artists, pack, step_artists, genre)
        SELECT song.id, spellings(concat_ws(' ', song.display_name, song.subtitle, song.translit_title, song.translit_subtitle)),
            spellings(concat_ws(' ', song.artist, song.translit_artist)), spellings(pack.display_name),
            spellings(ifnull((SELECT group_concat(DISTINCT artist_text) FROM steps WHERE steps.song = song.id), '')),
            spellings(ifnull(song.genre, ''))
        FROM song JOIN pack ON pack.id = song.pack WHERE song.id = ?";
    conn.prepare_cached(sql)?.execute([id])?;
    Ok(())
}

/// The folders of a song, for its files and its origin in the index.
fn folders(conn: &Connection, path: &str) -> Result<(String, String), Error> {
    let sql = "SELECT pack_folder, folder_name FROM song WHERE path = ?";
    let found = conn
        .query_row(sql, [path], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .optional()?;
    found.ok_or_else(|| error::not_found(path))
}

/// Takes a song and its choices out of the index. [`app::settle`] must follow.
///
/// # Errors
///
/// `NOT_FOUND`, or if the database cannot be written.
pub fn remove(conn: &Connection, path: &str) -> Result<Song, Error> {
    let song = get(conn, path)?;
    let (pack_folder, song_folder) = folders(conn, path)?;
    delete(conn, path)?;
    conn.execute(
        // Another song folder can have this pack too.
        "DELETE FROM origin WHERE pack_folder = ?1 AND song_folder = ?2
            AND NOT EXISTS (SELECT 1 FROM song WHERE pack_folder = ?1 AND folder_name = ?2)",
        params![pack_folder, song_folder],
    )?;
    Ok(song)
}

/// Takes a song out of the index, if it is there. [`app::settle`] must follow.
///
/// # Errors
///
/// If the database cannot be written.
pub fn delete(conn: &Connection, path: &str) -> Result<(), Error> {
    let sql = "DELETE FROM song_text WHERE rowid = (SELECT id FROM song WHERE path = ?)";
    conn.prepare_cached(sql)?.execute([path])?;
    conn.prepare_cached("DELETE FROM song WHERE path = ?")?
        .execute([path])?;
    Ok(())
}

/// Finds the copies again (ADR-0020). Call it after songs came or went.
///
/// # Errors
///
/// If the database cannot be written.
pub fn settle(conn: &Connection) -> Result<(), Error> {
    // All charts without an arrow have the same hash, and are not the same song.
    let sql = "SELECT steps.song, steps.chart FROM steps JOIN chart ON chart.id = steps.chart
        WHERE ifnull(chart.stats ->> '$.stepCount', 1) > 0";
    let mut pairs = conn.prepare(sql)?;
    let pairs = pairs.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    let groups = copies::groups(pairs.collect::<Result<Vec<_>, _>>()?);
    let mut songs = conn.prepare("SELECT id, copies FROM song")?;
    let songs = songs.query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?)))?;
    let mut update = conn.prepare("UPDATE song SET copies = ? WHERE id = ?")?;
    for song in songs.collect::<Result<Vec<_>, _>>()? {
        let (id, old) = song;
        let new = groups.get(&id).copied().unwrap_or(id);
        if new != old {
            update.execute([new, id])?;
        }
    }
    Ok(())
}

/// The text for `has_step_artist()` of one of the steps.
#[must_use]
pub fn artist_text(texts: [&Option<String>; 3]) -> String {
    let texts = texts.into_iter().flatten().map(|text| fold(text));
    // A line end is in none of them, so no text is found across two.
    texts.collect::<Vec<_>>().join("\n")
}
