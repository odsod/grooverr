//! The functions of the filters, such as `in_playlist()`, with their SQL.
//!
//! They are here and not in the module of their list, because they ask for resources that come after it (ADR-0016). Those for
//! songs also find copies, if a player thinks of all copies as one song (ADR-0020).

use grooverr_proto::v1::StepsType;

use crate::server::filter::{Argument, Function, names};

/// The publication that is this pack, by slug, exact name and song count (ADR-0037).
macro_rules! publication_of_pack {
    () => {
        "(SELECT publication.path FROM publication
            WHERE publication.slug = pack.slug
            ORDER BY (publication.search = pack.folded_name) DESC,
                (CAST(json_extract(publication.value, '$.songCount') AS INTEGER) IS NOT NULL
                    AND CAST(json_extract(publication.value, '$.songCount') AS INTEGER)
                        = (SELECT count(*) FROM song WHERE song.pack = pack.id)) DESC,
                publication.path LIMIT 1)"
    };
}
pub(crate) use publication_of_pack;

/// The profiles of sites that a path means, as SQL with one `?`, or the name of a value. One with `-` means those that are `monitored`, on sites that are on.
macro_rules! asked_site_profiles {
    () => {
        $crate::server::functions::asked_site_profiles!("?")
    };
    ($value:literal) => {
        concat!(
            "(SELECT site_profile.path FROM (SELECT ",
            $value,
            " AS path) asked
            JOIN site_profile ON site_profile.path GLOB asked.path
            WHERE site_profile.path = asked.path OR (site_profile.monitored AND EXISTS (
                SELECT 1 FROM site WHERE site.enabled AND site_profile.path GLOB site.path || '/profiles/*')))"
        )
    };
}
pub(crate) use asked_site_profiles;

const fn one(argument: Argument) -> [Option<Argument>; 3] {
    [Some(argument), None, None]
}

const fn path(name: &'static str, table: &'static str, sql: &'static str) -> Function {
    Function {
        name,
        arguments: one(Argument::Path(table, "path")),
        sql,
        number: false,
        order: None,
    }
}

/// `search()` in what Grooverr has, with the order that puts what fits best first.
const fn words(sql: &'static str, order: &'static str) -> Function {
    Function {
        name: "search",
        arguments: one(Argument::Words),
        sql,
        number: false,
        order: Some(order),
    }
}

/// For `ListSongs`.
pub const SONG: &[Function] = &[
    words(
        "song.id IN (SELECT rowid FROM song_text WHERE song_text MATCH fts5_question(?))",
        "min(fit_rank(song.display_name, :first), fit_rank(song.translit_title, :first))",
    ),
    path(
        "in_publication",
        "publication",
        "song.id IN (SELECT steps.song FROM chart_publication
            JOIN chart ON chart.path = 'charts/' || chart_publication.hash
            JOIN steps ON steps.chart = chart.id
            WHERE chart_publication.publication GLOB ?)",
    ),
    Function {
        name: "has_step_artist",
        arguments: one(Argument::Folded),
        sql: "song.id IN (SELECT song FROM steps WHERE instr(artist_text, ?) > 0)",
        number: false,
        order: None,
    },
    path(
        "in_playlist",
        "playlist",
        "song.copies IN (SELECT listed.copies FROM playlist
            JOIN playlist_entry entry ON entry.playlist = playlist.id
            JOIN song listed ON entry.song_folder = listed.folder_name AND entry.pack_folder = listed.pack_folder
                AND listed.pack IN (SELECT id FROM pack WHERE is_first)
            WHERE playlist.path GLOB ?)",
    ),
    path(
        "in_playlist_of",
        "player",
        "song.copies IN (SELECT listed.copies FROM player JOIN game_profile ON game_profile.player = player.id
            JOIN playlist ON playlist.profile = game_profile.id
            JOIN playlist_entry entry ON entry.playlist = playlist.id
            JOIN song listed ON entry.song_folder = listed.folder_name AND entry.pack_folder = listed.pack_folder
                AND listed.pack IN (SELECT id FROM pack WHERE is_first)
            WHERE player.path GLOB ?)",
    ),
    // Not its copies: to play the course, the game needs this one. An entry can also name no pack.
    path(
        "in_course",
        "course",
        "song.id IN (SELECT listed.id FROM course JOIN course_entry entry ON entry.course = course.id
            JOIN song listed ON entry.song_folder = listed.folder_name
                AND (entry.pack_folder IS NULL OR entry.pack_folder = listed.pack_folder) AND listed.pack IN (SELECT id FROM pack WHERE is_first)
            WHERE course.path GLOB ?)",
    ),
    path(
        "favorited_by",
        "player",
        "song.copies IN (SELECT liked.copies FROM player
            JOIN favorite ON favorite.player = player.id AND favorite.type = 'CHART'
            JOIN chart ON chart.path = 'charts/' || favorite.target
            JOIN steps ON steps.chart = chart.id JOIN song liked ON liked.id = steps.song
            WHERE player.path GLOB ?)",
    ),
    // Not all copies: a play belongs to a chart (ADR-0020), and a copy can lack that one.
    path(
        "played_by",
        "player",
        "song.id IN (SELECT steps.song FROM player JOIN play ON play.player = player.id
            JOIN chart ON chart.path = 'charts/' || play.hash JOIN steps ON steps.chart = chart.id
            WHERE player.path GLOB ?)",
    ),
];

/// For `ListCharts`.
pub const CHART: &[Function] = &[
    words(
        "chart.id IN (SELECT chart FROM steps WHERE song IN (SELECT rowid FROM song_text WHERE song_text MATCH fts5_question(?)))",
        "(SELECT min(fit_rank(named.display_name, :first), fit_rank(named.translit_title, :first)) FROM song named WHERE named.id = chart.song)",
    ),
    Function {
        name: "has_step_artist",
        arguments: one(Argument::Folded),
        sql: "chart.id IN (SELECT chart FROM steps WHERE instr(artist_text, ?) > 0)",
        number: false,
        order: None,
    },
    path(
        "in_song",
        "song",
        "chart.id IN (SELECT steps.chart FROM song JOIN steps ON steps.song = song.id WHERE song.path GLOB ?)",
    ),
    path(
        "favorited_by",
        "player",
        "chart.path IN (SELECT 'charts/' || favorite.target FROM player
            JOIN favorite ON favorite.player = player.id AND favorite.type = 'CHART' WHERE player.path GLOB ?)",
    ),
    path(
        "played_by",
        "player",
        "chart.path IN (SELECT 'charts/' || play.hash FROM player JOIN play ON play.player = player.id
            WHERE player.path GLOB ?)",
    ),
    path(
        "in_playlist",
        "playlist",
        "chart.id IN (SELECT steps.chart FROM playlist JOIN playlist_entry entry ON entry.playlist = playlist.id
            JOIN song ON entry.song_folder = song.folder_name AND entry.pack_folder = song.pack_folder
                AND song.pack IN (SELECT id FROM pack WHERE is_first)
            JOIN steps ON steps.song = song.id WHERE playlist.path GLOB ?)",
    ),
    path(
        "in_playlist_of",
        "player",
        "chart.id IN (SELECT steps.chart FROM player JOIN game_profile ON game_profile.player = player.id
            JOIN playlist ON playlist.profile = game_profile.id
            JOIN playlist_entry entry ON entry.playlist = playlist.id
            JOIN song ON entry.song_folder = song.folder_name AND entry.pack_folder = song.pack_folder
                AND song.pack IN (SELECT id FROM pack WHERE is_first)
            JOIN steps ON steps.song = song.id WHERE player.path GLOB ?)",
    ),
    path(
        "in_course",
        "course",
        "chart.id IN (SELECT steps.chart FROM course JOIN course_entry entry ON entry.course = course.id
            JOIN song ON entry.song_folder = song.folder_name
                AND (entry.pack_folder IS NULL OR entry.pack_folder = song.pack_folder) AND song.pack IN (SELECT id FROM pack WHERE is_first)
            JOIN steps ON steps.song = song.id WHERE course.path GLOB ?)",
    ),
];

/// For `ListPacks`.
pub const PACK: &[Function] = &[
    words(
        "fits(concat_ws(' ', pack.display_name, pack.folder_name, pack.series_display_name), ?)",
        "fit_rank(pack.display_name, :first)",
    ),
    path(
        "favorited_by",
        "player",
        "pack.folder_name IN (SELECT favorite.target FROM player
            JOIN favorite ON favorite.player = player.id AND favorite.type = 'PACK' WHERE player.path GLOB ?)",
    ),
];

/// For `ListSeries`.
pub const SERIES: &[Function] = &[
    words(
        "fits(series.display_name, ?)",
        "fit_rank(series.display_name, :first)",
    ),
    path(
        "favorited_by",
        "player",
        "series.display_name IN (SELECT favorite.target FROM player
            JOIN favorite ON favorite.player = player.id AND favorite.type = 'SERIES' WHERE player.path GLOB ?)",
    ),
];

const CHART_COUNT: &str = "CASE WHEN json_extract(publication.value, '$.levels') IS NULL OR json_array_length(json_extract(publication.value, '$.levels')) = 0 THEN NULL ELSE COALESCE((SELECT sum(CAST(json_extract(item.value, '$.chartCount') AS INTEGER)) FROM json_each(json_extract(publication.value, '$.levels')) item WHERE CAST(json_extract(item.value, '$.level') AS INTEGER) BETWEEN ? AND ?), 0) END";

const CHART_COUNT_TYPE: &str = "CASE WHEN json_extract(publication.value, '$.levels') IS NULL OR json_array_length(json_extract(publication.value, '$.levels')) = 0 THEN NULL ELSE COALESCE((SELECT sum(CAST(json_extract(item.value, '$.chartCount') AS INTEGER)) FROM json_each(json_extract(publication.value, '$.levels')) item WHERE json_extract(item.value, '$.stepsType') = ? AND CAST(json_extract(item.value, '$.level') AS INTEGER) BETWEEN ? AND ?), 0) END";

/// For `ListPublications`.
pub const PUBLICATION: &[Function] = &[
    words(
        "fits(publication.search, ?)",
        "fit_rank(publication.search, :first)",
    ),
    Function {
        name: "chart_count",
        arguments: [Some(Argument::Number), Some(Argument::Number), None],
        sql: CHART_COUNT,
        number: true,
        order: None,
    },
    Function {
        name: "chart_count",
        arguments: [
            Some(Argument::Name(names::<StepsType>)),
            Some(Argument::Number),
            Some(Argument::Number),
        ],
        sql: CHART_COUNT_TYPE,
        number: true,
        order: None,
    },
    Function {
        name: "has_song",
        arguments: one(Argument::ExactPath("song", "path")),
        sql: "publication.path IN (SELECT chart_publication.publication FROM song
            JOIN steps ON steps.song = song.id
            JOIN chart ON chart.id = steps.chart
            JOIN chart_publication ON chart_publication.hash = substr(chart.path, 8)
            WHERE song.path = ?)",
        number: false,
        order: Some(
            "(strftime('%Y-%m-%dT%H:%M:%fZ', json_extract(publication.value, '$.publishTime')) IS NULL),
                strftime('%Y-%m-%dT%H:%M:%fZ', json_extract(publication.value, '$.publishTime'))",
        ),
    },
    Function {
        name: "played_by",
        arguments: one(Argument::Path("site_profile", "path")),
        sql: concat!(
            "publication.path IN (SELECT chart_publication.publication FROM site_play
                JOIN chart_publication ON chart_publication.hash = site_play.hash
                WHERE site_play.player IN ",
            asked_site_profiles!(),
            ")"
        ),
        number: false,
        order: Some(
            concat!(
                "(SELECT -max(unixepoch(site_play.receive_time, 'subsec')) FROM chart_publication
                    JOIN site_play ON site_play.hash = chart_publication.hash
                    WHERE chart_publication.publication = publication.path AND site_play.player IN ",
                asked_site_profiles!(":first"),
                ")"
            ),
        ),
    },
    Function {
        name: "has_songs_by",
        arguments: [
            Some(Argument::ExactPath("step_artist", "path")),
            None,
            None,
        ],
        sql: "publication.slug IN (SELECT name_slug(pack.value) FROM site_answer, json_each(site_answer.answer) AS pack
            WHERE site_answer.query = 'credit:' || substr(?, length('step-artists/') + 1))",
        number: false,
        order: None,
    },
];

/// `played_by()` of `ListPublicationSongs`. Each `item` is the JSON of a song.
pub const PLAYED_BY_SONG: Function = Function {
    name: "played_by",
    arguments: one(Argument::Path("site_profile", "path")),
    sql: concat!(
        "item.value ->> 'path' IN (SELECT chart_publication_song.path FROM site_play
            JOIN chart_publication_song ON chart_publication_song.hash = site_play.hash
            WHERE site_play.player IN ",
        asked_site_profiles!(),
        ")"
    ),
    number: false,
    order: Some(concat!(
        "(SELECT -max(unixepoch(site_play.receive_time, 'subsec')) FROM chart_publication_song
                JOIN site_play ON site_play.hash = chart_publication_song.hash
                WHERE chart_publication_song.path = item.value ->> 'path' AND site_play.player IN ",
        asked_site_profiles!(":first"),
        ")"
    )),
};

/// For `ListPlaylists`.
pub const PLAYLIST: &[Function] = &[path(
    "has_song",
    "song",
    "playlist.id IN (SELECT entry.playlist FROM song asked JOIN song listed ON listed.copies = asked.copies
        JOIN playlist_entry entry ON entry.song_folder = listed.folder_name AND entry.pack_folder = listed.pack_folder
            AND listed.pack IN (SELECT id FROM pack WHERE is_first)
        WHERE asked.path GLOB ?)",
)];
