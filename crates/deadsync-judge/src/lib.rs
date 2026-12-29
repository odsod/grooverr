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
use deadsync_score::{
    LOCAL_SCORE_VERSION, LocalScoreEntry, ScoreProfilePaths, grade_from_itg, grade_to_code,
    write_local_score_entry_for_profile,
};
use deadsync_simfile::{
    app_runtime::{ScanPaths, init_paths, scan_and_load_songs_with_progress_counts},
    course::{CourseFile, parse_course_file},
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

/// A course, as the game reads it.
pub type JudgedCourse = CourseFile;

/// Reads a course file with DeadSync's own parser.
///
/// # Errors
///
/// If the file cannot be read, or DeadSync does not accept it.
pub fn course(path: &Path) -> io::Result<JudgedCourse> {
    parse_course_file(path).map_err(io::Error::other)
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

/// A score file to write, as a test of the files that the game writes. Values in percent are 0 to 100.
#[derive(Debug, Clone)]
pub struct ScoreFile {
    /// When it was played, in milliseconds since the Unix epoch.
    pub played_at_ms: i64,
    /// The score, in percent.
    pub score_percent: f64,
    /// The EX score, in percent.
    pub ex_score_percent: f64,
    /// The hard EX score, in percent.
    pub hard_ex_score_percent: f64,
    /// The grade as `ITGmania` names it, such as `Tier01` or `Failed`.
    pub grade: &'static str,
    /// How far into the music the player failed, in seconds. Not set when they passed.
    pub fail_seconds: Option<f32>,
    /// The speed of the music.
    pub music_rate: f32,
    /// Fantastic, Excellent, Great, Decent, Way Off, Miss.
    pub judgments: [u32; 6],
    /// Holds held, and all holds.
    pub holds: [u32; 2],
    /// Rolls held, and all rolls.
    pub rolls: [u32; 2],
    /// Mines avoided, and all mines.
    pub mines: [u32; 2],
    /// Hands hit.
    pub hands: u32,
}

impl Default for ScoreFile {
    fn default() -> Self {
        Self {
            played_at_ms: 1_767_225_600_000,
            score_percent: 99.0,
            ex_score_percent: 0.0,
            hard_ex_score_percent: 0.0,
            grade: "Tier01",
            fail_seconds: None,
            music_rate: 1.0,
            judgments: [100, 0, 0, 0, 0, 0],
            holds: [0, 0],
            rolls: [0, 0],
            mines: [0, 0],
            hands: 0,
        }
    }
}

/// Writes one local score file with DeadSync's own encoder, as the game does. Gives its path.
///
/// # Errors
///
/// If the grade is not known, or the file cannot be written.
pub fn write_score(profile: &Path, hash: &str, score: &ScoreFile) -> io::Result<PathBuf> {
    let grade = grade_from_itg(score.grade).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("there is no grade `{}`", score.grade),
        )
    })?;
    let mut entry = LocalScoreEntry {
        version: LOCAL_SCORE_VERSION,
        played_at_ms: score.played_at_ms,
        music_rate: score.music_rate,
        score_percent: score.score_percent / 100.0,
        grade_code: grade_to_code(grade),
        lamp_index: None,
        lamp_judge_count: None,
        ex_score_percent: score.ex_score_percent,
        hard_ex_score_percent: score.hard_ex_score_percent,
        judgment_counts: score.judgments,
        holds_held: score.holds[0],
        holds_total: score.holds[1],
        rolls_held: score.rolls[0],
        rolls_total: score.rolls[1],
        mines_avoided: score.mines[0],
        mines_total: score.mines[1],
        hands_achieved: score.hands,
        fail_time: score.fail_seconds,
        beat0_time_ns: 0,
        replay: Vec::new(),
    };
    let paths = ScoreProfilePaths::new(profile);
    let written = write_local_score_entry_for_profile(&paths, hash, &mut entry)
        .map_err(|error| io::Error::other(format!("{error:?}")))?;
    Ok(written.path)
}

/// The favorites of a profile, read by DeadSync's own code.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct JudgedFavorites {
    /// The hashes of the charts.
    pub charts: std::collections::BTreeSet<String>,
    /// The names of the packs.
    pub packs: std::collections::BTreeSet<String>,
    /// The names of the series.
    pub series: std::collections::BTreeSet<String>,
}

/// Reads the favorite files of a profile as DeadSync does.
#[must_use]
pub fn favorites(profile: &Path) -> JudgedFavorites {
    JudgedFavorites {
        charts: deadsync_profile::load_favorites_dir(profile)
            .into_iter()
            .collect(),
        packs: deadsync_profile::load_favorited_packs_dir(profile)
            .into_iter()
            .collect(),
        series: deadsync_profile::load_favorited_series_dir(profile)
            .into_iter()
            .collect(),
    }
}
