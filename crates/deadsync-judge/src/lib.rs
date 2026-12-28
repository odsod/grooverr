//! Loads a folder of songs as the game does, to compare it with what grooverr says (ADR-0029).
//!
//! It uses DeadSync's own loading code and nothing of ours, not even `grooverr-deadsync`. We use the same parser in our own
//! way, and that is where our mistakes are.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use deadlib_audio_decode::{DecodeOptions, file_length_seconds};
use deadsync_chart::{SongData, SyncPref};
use deadsync_simfile::{
    app_runtime::{ScanPaths, init_paths, scan_and_load_songs_with_progress_counts},
    playlist::{PlaylistSongSource, build_playlist_song_lookup, for_each_playlist_section},
    runtime_cache::get_song_cache,
    scan::{SongLoadOptions, SongScanMode},
};

/// A pack, as the game has it.
#[derive(Debug, Clone, PartialEq)]
pub struct JudgedPack {
    /// The name of the folder.
    pub folder_name: String,
    /// The name that the game shows.
    pub display_name: String,
    /// The sync of `Pack.ini`: `NULL`, `ITG`, or nothing.
    pub sync: Option<&'static str>,
    /// The songs, in the order of the game.
    pub songs: Vec<JudgedSong>,
}

/// A song, as the game has it.
#[derive(Debug, Clone, PartialEq)]
pub struct JudgedSong {
    /// The simfile that the game reads.
    pub simfile: PathBuf,
    /// The title.
    pub title: String,
    /// The subtitle.
    pub subtitle: String,
    /// The artist.
    pub artist: String,
    /// The length of the music. 0 if the game does not know it.
    pub music_length_seconds: f32,
    /// The charts that can be played, in the order of the simfile.
    pub charts: Vec<JudgedChart>,
}

/// A chart, as the game has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JudgedChart {
    /// The hash.
    pub hash: String,
    /// The type, such as `dance-single`.
    pub steps_type: String,
    /// The slot, such as `Challenge`.
    pub difficulty: String,
    /// The level.
    pub level: u32,
}

/// A section of a playlist, as the game shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JudgedSection {
    /// The heading. It is the name of the playlist for songs before the first one.
    pub name: String,
    /// The simfiles of the songs, in their order. The game leaves out a line that it does not know.
    pub songs: Vec<PathBuf>,
}

/// Loads all packs in `songs`. `cache` is an empty folder for the game to write in.
///
/// # Errors
///
/// If the folder for the cache cannot be used.
///
/// # Panics
///
/// If it is called two times: the game keeps its songs in one place for the whole process. `nextest` runs each test in its
/// own.
pub fn load(songs: &Path, cache: &Path) -> io::Result<Vec<JudgedPack>> {
    static USED: AtomicBool = AtomicBool::new(false);
    assert!(
        !USED.swap(true, Ordering::SeqCst),
        "the judge can load only once in a process"
    );

    let courses = cache.join("courses");
    fs::create_dir_all(&courses)?;
    let paths = ScanPaths {
        song_cache: cache.join("songs"),
        extra_songs: Vec::new(),
        extra_courses: Vec::new(),
        autogen_courses: courses,
        song_movies: Vec::new(),
        random_movies: Vec::new(),
        bg_animations: Vec::new(),
    };
    init_paths(paths, music_length).map_err(io::Error::other)?;
    let options = SongLoadOptions {
        fastload: false,
        cachesongs: false,
        global_offset_seconds: 0.0,
        song_parsing_threads: 0,
    };
    scan_and_load_songs_with_progress_counts(
        songs,
        Vec::new(),
        options,
        SongScanMode::Reload,
        &mut |_, _, _, _| {},
        |_| true,
    );
    let packs = get_song_cache();
    let packs = packs.iter().map(|pack| JudgedPack {
        folder_name: pack.group_name.clone(),
        display_name: pack.name.clone(),
        sync: match pack.sync_pref {
            SyncPref::Default => None,
            SyncPref::Null => Some("NULL"),
            SyncPref::Itg => Some("ITG"),
        },
        songs: pack.songs.iter().map(|song| judged_song(song)).collect(),
    });
    Ok(packs.collect())
}

/// The text of a playlist, as the game shows it with the songs of [`load`]. `name` is the name of the file.
#[must_use]
pub fn playlist(text: &str, name: &str) -> Vec<JudgedSection> {
    let packs = get_song_cache();
    let songs = packs.iter().flat_map(|pack| {
        pack.songs.iter().map(|song| PlaylistSongSource {
            group_name: Some(pack.group_name.clone()),
            song: Arc::clone(song),
            lobby_path: None,
        })
    });
    let lookup = build_playlist_song_lookup(songs);
    let mut sections = Vec::new();
    for_each_playlist_section(text, name, &lookup, |name, songs| {
        sections.push(JudgedSection {
            name: name.to_owned(),
            songs: songs.map(|song| song.simfile_path.clone()).collect(),
        });
    });
    sections
}

fn judged_song(song: &SongData) -> JudgedSong {
    let charts = song.charts.iter().map(|chart| JudgedChart {
        hash: chart.short_hash.clone(),
        steps_type: chart.chart_type.clone(),
        difficulty: chart.difficulty.clone(),
        level: chart.meter,
    });
    JudgedSong {
        simfile: song.simfile_path.clone(),
        title: song.title.clone(),
        subtitle: song.subtitle.clone(),
        artist: song.artist.clone(),
        music_length_seconds: song.music_length_seconds,
        charts: charts.collect(),
    }
}

/// With the options that the game has.
fn music_length(music: &Path) -> Result<f32, String> {
    let options = DecodeOptions {
        mp3_gapless: false,
        mp3_info_silence: true,
    };
    file_length_seconds(music, options)
}
