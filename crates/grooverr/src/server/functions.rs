//! The functions of the filters, such as `in_playlist()`, with their SQL.
//!
//! They are here and not in the module of their list, because they ask for resources that come after it (ADR-0016). Those for
//! songs also find copies, if a player thinks of all copies as one song (ADR-0020).

use crate::server::filter::{Argument, Function};

const fn path(name: &'static str, table: &'static str, sql: &'static str) -> Function {
    Function {
        name,
        argument: Argument::Path(table),
        sql,
    }
}

const fn words(sql: &'static str) -> Function {
    Function {
        name: "search",
        argument: Argument::Folded,
        sql,
    }
}

const SEARCH: Function = Function {
    name: "search",
    argument: Argument::Words,
    sql: "song.id IN (SELECT rowid FROM song_text WHERE song_text MATCH ?)",
};

/// For `ListSongs`.
pub const SONG: &[Function] = &[
    SEARCH,
    Function {
        name: "has_step_artist",
        argument: Argument::Folded,
        sql: "song.id IN (SELECT song FROM steps WHERE instr(artist_text, ?) > 0)",
    },
    path(
        "in_projection",
        "projection",
        "(song.pack_folder, song.folder_name) IN (SELECT pack_folder, song_folder FROM projection_song WHERE projection GLOB ?)",
    ),
    path("in_library", "library", "song.library GLOB ?"),
    path(
        "in_playlist",
        "playlist",
        "song.copies IN (SELECT listed.copies FROM playlist
            JOIN playlist_entry entry ON entry.playlist = playlist.id
            JOIN song listed ON entry.song_folder = listed.folder_name AND entry.pack_folder = listed.pack_folder
            WHERE playlist.path GLOB ?)",
    ),
    path(
        "in_playlist_of",
        "player",
        "song.copies IN (SELECT listed.copies FROM player JOIN playlist ON playlist.player = player.id
            JOIN playlist_entry entry ON entry.playlist = playlist.id
            JOIN song listed ON entry.song_folder = listed.folder_name AND entry.pack_folder = listed.pack_folder
            WHERE player.path GLOB ?)",
    ),
    // Not its copies: to play the course, the game needs this one. An entry can also name no pack.
    path(
        "in_course",
        "course",
        "song.id IN (SELECT listed.id FROM course JOIN course_entry entry ON entry.course = course.id
            JOIN song listed ON entry.song_folder = listed.folder_name
                AND (entry.pack_folder IS NULL OR entry.pack_folder = listed.pack_folder)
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
    // Not all copies: a score belongs to a chart (ADR-0020), and a copy can lack that one.
    path(
        "played_by",
        "player",
        "song.id IN (SELECT steps.song FROM player JOIN score ON score.player = player.id
            JOIN chart ON chart.path = 'charts/' || score.hash JOIN steps ON steps.chart = chart.id
            WHERE player.path GLOB ?)",
    ),
];

/// For `ListCharts`.
pub const CHART: &[Function] = &[
    Function {
        name: "search",
        argument: Argument::Words,
        sql: "chart.id IN (SELECT chart FROM steps WHERE song IN (SELECT rowid FROM song_text WHERE song_text MATCH ?))",
    },
    Function {
        name: "has_step_artist",
        argument: Argument::Folded,
        sql: "chart.id IN (SELECT chart FROM steps WHERE instr(artist_text, ?) > 0)",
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
        "chart.path IN (SELECT 'charts/' || score.hash FROM player JOIN score ON score.player = player.id
            WHERE player.path GLOB ?)",
    ),
    path(
        "in_projection",
        "projection",
        "chart.id IN (SELECT steps.chart FROM projection_song built
            JOIN song ON song.folder_name = built.song_folder AND song.pack_folder = built.pack_folder
            JOIN steps ON steps.song = song.id WHERE built.projection GLOB ?)",
    ),
    path(
        "in_playlist",
        "playlist",
        "chart.id IN (SELECT steps.chart FROM playlist JOIN playlist_entry entry ON entry.playlist = playlist.id
            JOIN song ON entry.song_folder = song.folder_name AND entry.pack_folder = song.pack_folder
            JOIN steps ON steps.song = song.id WHERE playlist.path GLOB ?)",
    ),
    path(
        "in_playlist_of",
        "player",
        "chart.id IN (SELECT steps.chart FROM player JOIN playlist ON playlist.player = player.id
            JOIN playlist_entry entry ON entry.playlist = playlist.id
            JOIN song ON entry.song_folder = song.folder_name AND entry.pack_folder = song.pack_folder
            JOIN steps ON steps.song = song.id WHERE player.path GLOB ?)",
    ),
    path(
        "in_course",
        "course",
        "chart.id IN (SELECT steps.chart FROM course JOIN course_entry entry ON entry.course = course.id
            JOIN song ON entry.song_folder = song.folder_name
                AND (entry.pack_folder IS NULL OR entry.pack_folder = song.pack_folder)
            JOIN steps ON steps.song = song.id WHERE course.path GLOB ?)",
    ),
];

/// For `ListPacks`.
pub const PACK: &[Function] = &[
    words("has_words(pack.display_name || ' ' || pack.folder_name, ?)"),
    path(
        "favorited_by",
        "player",
        "pack.folder_name IN (SELECT favorite.target FROM player
            JOIN favorite ON favorite.player = player.id AND favorite.type = 'PACK' WHERE player.path GLOB ?)",
    ),
];

/// For `ListSeries`.
pub const SERIES: &[Function] = &[
    words("has_words(series.display_name, ?)"),
    path(
        "favorited_by",
        "player",
        "series.display_name IN (SELECT favorite.target FROM player
            JOIN favorite ON favorite.player = player.id AND favorite.type = 'SERIES' WHERE player.path GLOB ?)",
    ),
];

/// For `ListPlaylists`.
pub const PLAYLIST: &[Function] = &[path(
    "has_song",
    "song",
    "playlist.id IN (SELECT entry.playlist FROM song asked JOIN song listed ON listed.copies = asked.copies
        JOIN playlist_entry entry ON entry.song_folder = listed.folder_name AND entry.pack_folder = listed.pack_folder
        WHERE asked.path GLOB ?)",
)];
