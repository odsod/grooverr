//! Loads a folder of songs as the game does, to compare it with what Grooverr says (ADR-0029).
//!
//! It uses DeadSync's own loading code and nothing of ours, not even `grooverr-deadsync`. We use the same parser in our own
//! way, and that is where our mistakes are.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
};

use deadlib_audio_decode::{DecodeOptions, file_length_seconds};
use deadsync_chart::{ChartData, SongData, SyncPref, song::sync_pref_offset};
pub use deadsync_core::note::NoteType;
use deadsync_rules::timing::BeatTimeCache;
use deadsync_score::{
    LOCAL_SCORE_VERSION, LocalScoreEntry, ScoreProfilePaths, grade_from_itg, grade_to_code,
    load_local_score_index_from_root, write_local_score_entry_for_profile,
};
use deadsync_simfile::{
    app_runtime::{
        ScanPaths, init_paths, load_gameplay_charts, scan_and_load_songs_with_progress_counts,
    },
    course::{CourseFile, parse_course_file},
    course_selection::course_score_hash,
    playlist::{PlaylistSongSource, build_playlist_song_lookup, for_each_playlist_section},
    runtime::RuntimeSongConfig,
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
    /// The text that the game sorts it by.
    pub sort_title: String,
    /// The image that the game shows for it.
    pub banner: Option<PathBuf>,
    /// The series in `Pack.ini`.
    pub series: String,
    /// The series implied by the folder nesting.
    pub folder_series: String,
    /// The year in `Pack.ini`, or 0 if it has none.
    pub year: i32,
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
    /// The song offset in seconds.
    pub offset: f32,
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

/// A note, as the game has it when a player starts the chart.
#[derive(Debug, Clone, PartialEq)]
pub struct JudgedNote {
    /// The type. The game has no fake: it is a `Tap` that is `fake`.
    pub kind: NoteType,
    /// The game does not judge it, because of its type or of its place in the simfile.
    pub fake: bool,
    /// The game jumps over it: it is in a warp.
    pub warped: bool,
    /// The column, from the left. The first is 0.
    pub column: usize,
    /// When, from the start of the music.
    pub start_seconds: f64,
    /// The end of a hold or a roll.
    pub end_seconds: Option<f64>,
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
/// The game keeps its scan paths in one place for the whole process. A second call uses those of the first, so give it the
/// same `cache`.
///
/// # Errors
///
/// If the folder for the cache cannot be used.
pub fn load(songs: &Path, cache: &Path) -> io::Result<Vec<JudgedPack>> {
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
    match init_paths(paths, music_length) {
        Ok(()) | Err("scan paths already initialized") => {}
        Err(error) => return Err(io::Error::other(error)),
    }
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
        sort_title: pack.sort_title.clone(),
        banner: pack.banner_path.clone(),
        series: pack.series.clone(),
        folder_series: pack.folder_series.clone(),
        year: pack.year,
        sync: match pack.sync_pref {
            SyncPref::Default => None,
            SyncPref::Null => Some("NULL"),
            SyncPref::Itg => Some("ITG"),
        },
        songs: pack.songs.iter().map(|song| judged_song(song)).collect(),
    });
    Ok(packs.collect())
}

/// The charts of a song with their notes, in the order of its `charts`. `pack` and `song` are its places in what [`load`] gave.
///
/// The settings are those of a new game: packs without a sync have none to correct.
///
/// # Errors
///
/// If the game cannot start the song.
pub fn notes(pack: usize, song: usize) -> io::Result<Vec<(JudgedChart, Vec<JudgedNote>)>> {
    let (song, sync) = {
        let packs = get_song_cache();
        (Arc::clone(&packs[pack].songs[song]), packs[pack].sync_pref)
    };
    let all = (0..song.charts.len()).collect::<Vec<_>>();
    let config = RuntimeSongConfig {
        fastload: false,
        cachesongs: false,
        global_offset_seconds: 0.0,
        capture_debug_logs: false,
    };
    let charts = load_gameplay_charts(&song, &all, config, |_| true).map_err(io::Error::other)?;
    let charts = charts.into_iter().zip(&song.charts).map(|(chart, about)| {
        // As `init_gameplay_runtime` does it. That one needs a player, a theme and a screen.
        let mut timing = chart.timing;
        timing.shift_group_offset_seconds(sync_pref_offset(sync, SyncPref::Null));
        let mut starts = BeatTimeCache::new(&timing);
        let mut ends = BeatTimeCache::new(&timing);
        let notes = chart.parsed_notes.iter().filter_map(|note| {
            let beat = timing.get_beat_for_row(note.row_index)?;
            let explicit = note.note_type == NoteType::Fake;
            let kind = if explicit {
                NoteType::Tap
            } else {
                note.note_type
            };
            let end = note
                .tail_row_index
                .filter(|_| matches!(kind, NoteType::Hold | NoteType::Roll));
            let end = end.and_then(|row| timing.get_beat_for_row(row));
            Some(JudgedNote {
                kind,
                fake: explicit || timing.is_fake_at_beat(beat),
                warped: timing.is_warp_at_beat(beat),
                column: note.column,
                start_seconds: seconds(timing.get_time_for_beat_ns_cached(beat, &mut starts)),
                end_seconds: end
                    .map(|beat| seconds(timing.get_time_for_beat_ns_cached(beat, &mut ends))),
            })
        });
        (judged_chart(about), notes.collect())
    });
    Ok(charts.collect())
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a song lasts much less than 104 days, where f64 is exact to the nanosecond"
)]
fn seconds(nanoseconds: i64) -> f64 {
    nanoseconds as f64 * 1e-9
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
    JudgedSong {
        simfile: song.simfile_path.clone(),
        title: song.title.clone(),
        subtitle: song.subtitle.clone(),
        artist: song.artist.clone(),
        music_length_seconds: song.music_length_seconds,
        offset: song.offset,
        charts: song.charts.iter().map(judged_chart).collect(),
    }
}

fn judged_chart(chart: &ChartData) -> JudgedChart {
    JudgedChart {
        hash: chart.short_hash.clone(),
        steps_type: chart.chart_type.clone(),
        difficulty: chart.difficulty.clone(),
        level: chart.meter,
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

/// The name under which the game keeps the scores of a course file, from the full path that the game has for it.
#[must_use]
pub fn course_hash(file: &str) -> String {
    course_score_hash(Path::new(file))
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

/// The best score of a chart in percent, as DeadSync shows it after it loads the profile.
#[must_use]
pub fn best_score(profile: &Path, hash: &str) -> Option<f64> {
    let root = ScoreProfilePaths::new(profile).local_dir();
    let index = load_local_score_index_from_root(&root);
    Some(index.best_itg.get(hash)?.score_percent * 100.0)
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
