//! Reads a simfile, as DeadSync does.

use std::{
    fmt, fs,
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    sync::atomic::{AtomicUsize, Ordering},
    thread,
};

use deadlib_audio_decode::{DecodeOptions, file_length_seconds};
use deadsync_rules::stream::stream_measure_densities;
use deadsync_rules::timing::TimingData;
use deadsync_simfile::{
    cache::{CachedNoteType, CachedParsedNote, SerializableChartData, SerializableSongData},
    media::is_bgchange_movie_path,
    song::{ParseSongOptions, SongAnalyzer, SongParseScratch, parse_song_file_in},
};
use grooverr_core::{id::sha256, steps_type};
use grooverr_proto::v1::{Chart, Difficulty, Song, StepsType, chart, song::AudioFormat};
use rssp::{
    parse::{
        ParsedChartEntry, ParsedSimfileData, SSC_VERSION_CHART_NAME_TAG, decode_unescape,
        extract_sections, parse_version,
    },
    timing::TimingFormat,
};

use crate::{
    dwi::{convert, is_dwi},
    movement::{FeetReader, trusted_rating},
    music::read_audio,
};

/// Reads simfiles. Each thread has its own, because it keeps its memory from one song to the next.
pub struct SongReader {
    options: ParseSongOptions,
    analyzer: SongAnalyzer,
    scratch: SongParseScratch,
    feet: FeetReader,
}

/// What is in a simfile.
#[derive(Debug)]
pub struct ReadSong {
    /// What the simfile says. `path`, the pack, the times and the sync are not set.
    pub song: Song,
    /// The charts, in the order of the simfile. Each has one entry in `steps`, without the path of the song.
    pub charts: Vec<Chart>,
    /// The files that belong to it.
    pub media: SongMedia,
}

/// The files of a song, and which part of the music to play first.
#[derive(Debug, Default)]
pub struct SongMedia {
    /// The music.
    pub music: Option<PathBuf>,
    /// The banner.
    pub banner: Option<PathBuf>,
    /// The background.
    pub background: Option<PathBuf>,
    /// The logo of who made the simfile.
    pub cdtitle: Option<PathBuf>,
    /// The square cover.
    pub jacket: Option<PathBuf>,
    /// Where the part to play first starts, in seconds.
    pub sample_start_seconds: Option<f64>,
    /// How long that part is.
    pub sample_length_seconds: Option<f64>,
    /// The videos behind it that it can do without (ADR-0056).
    pub videos: Vec<Video>,
}

/// A video in the folder of a song.
#[derive(Debug)]
pub struct Video {
    /// The file.
    pub file: PathBuf,
    /// Its size.
    pub bytes: u64,
}

/// A simfile that cannot be read.
#[derive(Debug, thiserror::Error)]
pub enum ReadError {
    /// The file cannot be opened.
    #[error("{file} cannot be opened: {source}")]
    File {
        /// The simfile.
        file: PathBuf,
        /// What the system says.
        source: std::io::Error,
    },
    /// The file is not a simfile that DeadSync reads.
    #[error("{file} is not a simfile that DeadSync can read: {reason}")]
    Content {
        /// The simfile.
        file: PathBuf,
        /// What DeadSync says.
        reason: String,
    },
}

impl Default for SongReader {
    fn default() -> Self {
        // The folders are only for videos that the game plays behind a song.
        let options = ParseSongOptions::new(Vec::new(), Vec::new(), Vec::new());
        Self {
            analyzer: SongAnalyzer::for_library(&options),
            options,
            scratch: SongParseScratch::default(),
            feet: FeetReader::default(),
        }
    }
}

impl fmt::Debug for SongReader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SongReader").finish_non_exhaustive()
    }
}

/// Reads many simfiles, with one thread for each core. `done` gets the place in the list, in any order, and says if it goes
/// on.
///
/// # Panics
///
/// If `done` does.
pub fn read_all(
    simfiles: &[&Path],
    done: impl Fn(usize, Result<ReadSong, ReadError>) -> bool + Sync,
) {
    let next = AtomicUsize::new(0);
    let threads = thread::available_parallelism().map_or(1, usize::from);
    thread::scope(|scope| {
        for _ in 0..threads.min(simfiles.len()) {
            scope.spawn(|| {
                let mut reader = SongReader::default();
                loop {
                    let place = next.fetch_add(1, Ordering::Relaxed);
                    let Some(simfile) = simfiles.get(place) else {
                        break;
                    };
                    // A fault in the parser must not stop all other songs.
                    let read = catch_unwind(AssertUnwindSafe(|| reader.read(simfile)));
                    let read = read.unwrap_or_else(|_| {
                        reader = SongReader::default();
                        Err(ReadError::Content {
                            file: simfile.to_path_buf(),
                            reason: "the parser had a fault".to_owned(),
                        })
                    });
                    if !done(place, read) {
                        break;
                    }
                }
            });
        }
    });
}

impl SongReader {
    /// Reads a simfile, and the length of its music.
    ///
    /// # Errors
    ///
    /// If the file cannot be opened, or DeadSync cannot read it.
    pub fn read(&mut self, simfile: &Path) -> Result<ReadSong, ReadError> {
        let not_readable = |reason| ReadError::Content {
            file: simfile.to_owned(),
            reason,
        };
        if is_dwi(simfile) {
            // DeadSync would only say that it does not know the format.
            convert(simfile.parent().unwrap_or(simfile))?;
            let reason = "it is a `.dwi`. ConvertSong or ConvertPack makes an `.sm` of it";
            return Err(not_readable(reason.to_owned()));
        }
        let bytes = fs::read(simfile).map_err(|source| ReadError::File {
            file: simfile.to_owned(),
            source,
        })?;
        let parsed = parse_song_file_in(
            simfile,
            &self.options,
            &self.analyzer,
            &mut self.scratch,
            music_length,
        )
        .map_err(not_readable)?;
        // DeadSync leaves out what the game does not show, so we also look at the tags.
        let extension = simfile.extension().unwrap_or_default().to_string_lossy();
        let tags = extract_sections(&bytes, &extension)
            .map_err(|error| not_readable(error.to_string()))?;
        let song = song(&parsed, &tags);
        let mut charts = charts(&parsed, &tags, &extension, &song);
        self.rate_movement(&mut charts, &bytes, &extension);
        Ok(ReadSong {
            charts,
            media: media(&parsed, &tags, simfile),
            song,
        })
    }

    /// DeadSync does not pass on the feet, so the simfile is analyzed once more.
    fn rate_movement(&mut self, charts: &mut [Chart], simfile: &[u8], extension: &str) {
        let is_single = |chart: &Chart| chart.steps_type == Some(StepsType::DANCE_SINGLE.into());
        if !charts.iter().any(is_single) {
            return;
        }
        let feet = self.feet.read(simfile, &extension.to_lowercase());
        for chart in charts.iter_mut().filter(|chart| is_single(chart)) {
            let hash = chart.path.as_deref().unwrap_or_default();
            let landings = feet.get(hash.trim_start_matches("charts/"));
            if let (Some(landings), Some(stats)) = (landings, chart.stats.as_option_mut()) {
                stats.movement_rating = trusted_rating(landings, stats.hand_share);
            }
        }
    }
}

/// The length of the music as DeadSync has it. It uses 0 if the length is not known.
fn music_length(music: Option<&Path>) -> f32 {
    let options = DecodeOptions {
        mp3_gapless: false,
        mp3_info_silence: true,
    };
    music
        .and_then(|music| file_length_seconds(music, options).ok())
        .unwrap_or(0.0)
}

fn song(parsed: &SerializableSongData, tags: &ParsedSimfileData<'_>) -> Song {
    let bpm = bpm_range(parsed.min_bpm, parsed.max_bpm);
    let music = parsed.music_path.as_deref().map(Path::new);
    let audio = music.and_then(|music| read_audio(music).ok());
    let format = audio.map_or(AudioFormat::AUDIO_FORMAT_UNKNOWN, |audio| audio.format);
    Song {
        display_name: text(&parsed.title),
        subtitle: text(&parsed.subtitle),
        artist: text(&parsed.artist),
        translit_title: text(&parsed.translit_title),
        translit_subtitle: text(&parsed.translit_subtitle),
        translit_artist: text(&parsed.translit_artist),
        genre: text(&parsed.genre),
        credit: tag(tags.credit),
        origin: tag(tags.origin),
        length_seconds: whole_seconds(parsed.music_length_seconds),
        min_bpm: bpm.map(|(min, _)| min),
        max_bpm: bpm.map(|(_, max)| max),
        display_bpm: tag(tags.display_bpm),
        offset_seconds: decimal(parsed.offset),
        has_lua: Some(parsed.has_lua),
        audio_format: music.map(|_| format.into()),
        audio_bitrate_kbps: audio.and_then(|audio| kbps(audio.bytes, parsed.music_length_seconds)),
        ..Song::default()
    }
}

/// All charts, also those that DeadSync cannot play. Of those, one without a note says nothing, and is left out.
fn charts(
    parsed: &SerializableSongData,
    tags: &ParsedSimfileData<'_>,
    extension: &str,
    song: &Song,
) -> Vec<Chart> {
    // DeadSync has its charts in the order of the simfile, so the next one is that of the next playable entry.
    let mut playable = parsed.charts.iter();
    let entries = tags
        .notes_list
        .iter()
        .filter(|entry| entry.field_count >= 5);
    entries
        .filter_map(|entry| {
            let is_playable = rssp::supported_stepstype_lanes_bytes(entry.fields[0]).is_some();
            if !is_playable && !has_notes(entry.note_data) {
                return None;
            }
            let mut chart = if is_playable {
                playable_chart(playable.next()?)
            } else {
                unplayed_chart(entry, extension)
            };
            chart.display_name.clone_from(&song.display_name);
            chart.artist.clone_from(&song.artist);
            chart.length_seconds = song.length_seconds;
            let steps = chart
                .steps
                .first_mut()
                .expect("both functions make one entry");
            name_steps(steps, entry, tags, extension);
            Some(chart)
        })
        .collect()
}

fn playable_chart(parsed: &SerializableChartData) -> Chart {
    let steps_type = steps_type::from_simfile(&parsed.chart_type);
    let bpm = bpm_range(parsed.min_bpm, parsed.max_bpm);
    Chart {
        path: Some(format!("charts/{}", parsed.short_hash)),
        steps_type: Some(steps_type.into()),
        steps: vec![chart::Steps {
            difficulty: Some(difficulty(&parsed.difficulty).into()),
            level: Some(count(parsed.meter)),
            ..chart::Steps::default()
        }],
        min_bpm: bpm.map(|(min, _)| min),
        max_bpm: bpm.map(|(_, max)| max),
        stats: stats(parsed, steps_type).into(),
        ..Chart::default()
    }
}

fn unplayed_chart(entry: &ParsedChartEntry<'_>, extension: &str) -> Chart {
    let [kind, description, slot, level, _] = entry
        .fields
        .map(|field| tag(Some(field)).unwrap_or_default());
    let steps_type = steps_type::from_simfile(&kind);
    let slot = rssp::resolve_difficulty_label(&slot, &description, &level, extension);
    Chart {
        path: Some(format!("charts/{}", unplayed_hash(&kind, entry.note_data))),
        steps_type: Some(steps_type.into()),
        simfile_steps_type: (steps_type == StepsType::STEPS_TYPE_UNKNOWN).then_some(kind),
        steps: vec![chart::Steps {
            difficulty: Some(difficulty(&slot).into()),
            // As DeadSync, for a level that is not a number.
            level: Some(level.parse().map_or(1, count)),
            ..chart::Steps::default()
        }],
        ..Chart::default()
    }
}

fn has_notes(notes: &[u8]) -> bool {
    let mut lines = notes.split(|byte| *byte == b'\n');
    lines.any(|line| {
        let is_note = |byte: &u8| !b"0,;".contains(byte) && !byte.is_ascii_whitespace();
        !line.trim_ascii_start().starts_with(b"//") && line.iter().any(is_note)
    })
}

/// DeadSync hashes only what it plays. So this one is ours: of the type, and the notes without spaces and comments.
fn unplayed_hash(kind: &str, notes: &[u8]) -> String {
    let notes = String::from_utf8_lossy(notes);
    let mut hashed = kind.to_ascii_lowercase();
    for line in notes.lines() {
        let line = line.split("//").next().unwrap_or_default();
        hashed.push('\n');
        hashed.extend(line.split_whitespace());
    }
    format!("grooverr-{}", &sha256(hashed.as_bytes())[..16])
}

/// What the simfile says about these steps, as it is there. Each format has other tags.
fn name_steps(
    steps: &mut chart::Steps,
    entry: &ParsedChartEntry<'_>,
    tags: &ParsedSimfileData<'_>,
    extension: &str,
) {
    let description = tag(Some(entry.fields[1]));
    steps.display_bpm = tag(entry.chart_display_bpm.as_deref());
    steps.has_attacks = Some(tag(entry.chart_attacks.as_deref()).is_some());
    if !extension.eq_ignore_ascii_case("ssc") {
        steps.description = description;
        return;
    }
    steps.credit = tag(Some(entry.fields[4]));
    // Older files have the name of the steps in the tag for the description.
    if parse_version(tags.version, TimingFormat::Ssc) < SSC_VERSION_CHART_NAME_TAG {
        steps.chart_name = description;
    } else {
        steps.chart_name = tag(entry.chart_name);
        steps.description = description;
    }
}

fn stats(parsed: &SerializableChartData, steps_type: StepsType) -> chart::Stats {
    let arrows = &parsed.stats;
    let share = |part: u32| {
        (arrows.total_steps > 0).then(|| f64::from(part) / f64::from(arrows.total_steps))
    };
    let mut stats = chart::Stats {
        step_count: Some(count(arrows.total_steps)),
        jump_count: Some(count(arrows.jumps)),
        hand_count: Some(count(arrows.hands)),
        hand_share: share(arrows.hands),
        jump_share: share(arrows.jumps),
        hold_count: Some(count(arrows.holds)),
        roll_count: Some(count(arrows.rolls)),
        mine_count: Some(count(arrows.mines)),
        lift_count: Some(count(arrows.lifts)),
        fake_count: Some(count(arrows.fakes)),
        arrow_count: Some(count(arrows.total_arrows)),
        peak_notes_per_second: parsed.max_nps.is_finite().then_some(parsed.max_nps),
        mean_notes_per_second: mean_notes_per_second(parsed),
        measure_count: i32::try_from(parsed.total_measures).ok(),
        stream_measure_count: Some(count(parsed.total_streams)),
        timed_stream_measure_count: timed_stream_measures(parsed),
        stream_breakdown: text(&parsed.detailed_breakdown),
        // DeadSync has 0 for a chart with too few streams.
        matrix_rating: (parsed.matrix_rating > 0.0).then_some(parsed.matrix_rating),
        ..chart::Stats::default()
    };
    // DeadSync works out the feet and the patterns only for these, and has 0 for all others.
    if matches!(
        steps_type,
        StepsType::DANCE_SINGLE | StepsType::DANCE_DOUBLE
    ) {
        let feet = &parsed.tech_counts;
        stats.crossover_count = Some(count(feet.crossovers));
        stats.half_crossover_count = Some(count(feet.half_crossovers));
        stats.full_crossover_count = Some(count(feet.full_crossovers));
        stats.footswitch_count = Some(count(feet.footswitches));
        stats.up_footswitch_count = Some(count(feet.up_footswitches));
        stats.down_footswitch_count = Some(count(feet.down_footswitches));
        stats.sideswitch_count = Some(count(feet.sideswitches));
        stats.jack_count = Some(count(feet.jacks));
        stats.bracket_count = Some(count(feet.brackets));
        stats.doublestep_count = Some(count(feet.doublesteps));
    }
    if steps_type == StepsType::DANCE_SINGLE {
        stats.patterns = patterns(parsed).into();
    }
    stats
}

/// The steps after the first one, for each second from there to the last. So an even stream has its own speed.
fn mean_notes_per_second(parsed: &SerializableChartData) -> Option<f64> {
    let segments = parsed.timing_segments.clone().into();
    let timing = TimingData::from_segments(parsed.offset, 0.0, &segments, &parsed.row_to_beat);
    let is_step = |note: &&CachedParsedNote| {
        !matches!(note.note_type, CachedNoteType::Mine | CachedNoteType::Fake)
    };
    let rows = parsed.parsed_notes.iter().filter(is_step);
    let mut beats = rows
        .filter_map(|note| timing.get_beat_for_row(usize::try_from(note.row_index).ok()?))
        .filter(|beat| timing.is_judgable_at_beat(*beat))
        .collect::<Vec<_>>();
    beats.sort_by(f32::total_cmp);
    beats.dedup();
    let time = |beat: &f32| f64::from(timing.get_time_for_beat(*beat));
    let seconds = time(beats.last()?) - time(beats.first()?);
    let after_first = u32::try_from(beats.len() - 1).ok()?;
    (seconds > 0.0).then(|| f64::from(after_first) / seconds)
}

/// The steps of a measure of stream, as DeadSync counts them.
const STREAM_STEPS: u8 = 16;
/// The steps of a measure of stream that takes a second or less.
const FAST_STREAM_STEPS: u8 = 8;

/// Measures of stream, also those of a fast song, which has its runs in eighths.
fn timed_stream_measures(parsed: &SerializableChartData) -> Option<i32> {
    let lanes = rssp::supported_stepstype_lanes_bytes(parsed.chart_type.as_bytes())?;
    let steps = stream_measure_densities(&parsed.notes, lanes);
    let measures = steps.iter().zip(&parsed.measure_nps_vec);
    let streams = measures.filter(|&(&steps, &steps_per_second)| {
        // In a second or less, there are at least as many steps per second as steps. DeadSync rounds the first.
        let is_fast = steps_per_second + 0.001 >= f64::from(steps);
        steps >= STREAM_STEPS || (is_fast && steps >= FAST_STREAM_STEPS)
    });
    i32::try_from(streams.count()).ok()
}

fn patterns(parsed: &SerializableChartData) -> chart::stats::Patterns {
    let patterns = &parsed.stamina_counts;
    chart::stats::Patterns {
        anchor_count: Some(count(patterns.anchors)),
        triangle_count: Some(count(patterns.triangles)),
        box_count: Some(count(patterns.boxes)),
        tower_count: Some(count(patterns.towers)),
        dorito_count: Some(count(patterns.doritos)),
        hip_breaker_count: Some(count(patterns.hip_breakers)),
        copter_count: Some(count(patterns.copters)),
        spiral_count: Some(count(patterns.spirals)),
        staircase_count: Some(count(patterns.staircases)),
        sweep_count: Some(count(patterns.sweeps)),
        candle_count: Some(count(patterns.candles)),
        mono_count: Some(count(patterns.mono)),
        ..chart::stats::Patterns::default()
    }
}

fn media(parsed: &SerializableSongData, tags: &ParsedSimfileData<'_>, simfile: &Path) -> SongMedia {
    let folder = simfile.parent().unwrap_or(Path::new(""));
    let path = |path: &Option<String>| path.as_ref().map(PathBuf::from);
    SongMedia {
        music: path(&parsed.music_path),
        banner: path(&parsed.banner_path),
        background: path(&parsed.background_path),
        cdtitle: path(&parsed.cdtitle_path),
        // DeadSync does not show it, so it does not look for it.
        jacket: tag(tags.jacket)
            .map(|name| folder.join(name))
            .filter(|file| file.is_file()),
        sample_start_seconds: parsed.sample_start.and_then(decimal),
        sample_length_seconds: parsed.sample_length.and_then(decimal),
        videos: videos(parsed, folder),
    }
}

/// The videos that can go: without them, the game still shows a picture behind the song, and its banner. A script can need any file.
fn videos(parsed: &SerializableSongData, folder: &Path) -> Vec<Video> {
    let banner = parsed.banner_path.as_deref().map(Path::new);
    let background = parsed.background_path.as_deref().map(Path::new);
    let has_picture = background.is_some_and(|file| !is_bgchange_movie_path(file));
    if parsed.has_lua || !has_picture {
        return Vec::new();
    }
    // A folder that cannot be read now is read again when it changes.
    let files = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut videos = files
        .filter_map(|entry| {
            let file = entry.path();
            let about = entry.metadata().ok()?;
            let can_go = is_bgchange_movie_path(&file) && !about.is_dir() && banner != Some(&file);
            can_go.then_some(Video {
                file,
                bytes: about.len(),
            })
        })
        .collect::<Vec<_>>();
    videos.sort_by(|a, b| a.file.cmp(&b.file));
    videos
}

pub(crate) fn difficulty(label: &str) -> Difficulty {
    match label.to_ascii_lowercase().as_str() {
        "beginner" => Difficulty::BEGINNER,
        "easy" => Difficulty::EASY,
        "medium" => Difficulty::MEDIUM,
        "hard" => Difficulty::HARD,
        "challenge" => Difficulty::CHALLENGE,
        // The games put all that they do not know there.
        _ => Difficulty::EDIT,
    }
}

/// The tempo, if the simfile has one that can be.
fn bpm_range(min: f64, max: f64) -> Option<(f64, f64)> {
    (min >= 0.0 && min <= max && max.is_finite()).then_some((min, max))
}

/// The value of a tag as the simfile has it, or `None` if it is empty.
/// The title in a simfile, without reading its charts. `extension` is `sm` or `ssc`.
#[must_use]
pub fn title(simfile: &[u8], extension: &str) -> Option<String> {
    tag(extract_sections(simfile, extension).ok()?.title)
}

fn tag(value: Option<&[u8]>) -> Option<String> {
    text(&decode_unescape(value?))
}

fn text(value: &str) -> Option<String> {
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

/// The number that a person wrote: `0.009`, and not the nearest `f32`, which is `0.008999999612569809`.
fn decimal(value: f32) -> Option<f64> {
    value
        .to_string()
        .parse()
        .ok()
        .filter(|value: &f64| value.is_finite())
}

/// 0 is what DeadSync has if it does not know the length.
/// The average, or nothing if the length is not known.
fn kbps(bytes: u64, seconds: f32) -> Option<i32> {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "no file of music is so large"
    )]
    (seconds > 0.0).then(|| (bytes as f64 * 8.0 / 1000.0 / f64::from(seconds)).round() as i32)
}

fn whole_seconds(seconds: f32) -> Option<i32> {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "music is shorter than 68 years"
    )]
    (seconds > 0.0).then(|| seconds.round() as i32)
}

/// The API has `int32`, as protobuf advises for JSON. No count is near its end.
pub(crate) fn count(value: u32) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The measures of stream of ten measures with so many steps at this tempo: as DeadSync counts them, and by time.
    fn streams(steps_in_measure: usize, bpm: &str) -> [Option<i32>; 2] {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("song.sm");
        let rows = ["1000", "0100", "0010", "0001"].iter().cycle();
        let rows = rows.take(steps_in_measure).copied().collect::<Vec<_>>();
        let notes = vec![rows.join("\n"); 10].join("\n,\n");
        let song = format!(
            "#TITLE:Song;\n#OFFSET:0;\n#BPMS:{bpm};\n#STOPS:;\n#NOTES:\ndance-single:\n:\nHard:\n9:\n0,0,0,0,0:\n{notes}\n;\n"
        );
        fs::write(&file, song).unwrap();
        let read = SongReader::default().read(&file).unwrap();
        let stats = read.charts[0].stats.as_option().unwrap();
        [stats.stream_measure_count, stats.timed_stream_measure_count]
    }

    /// The average of a chart with these measures.
    fn mean(header: &str, measures: &[&str]) -> Option<f64> {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("song.sm");
        let notes = measures.join("\n,\n");
        let song = format!(
            "#TITLE:Song;\n#OFFSET:0;\n{header}\n#NOTES:\ndance-single:\n:\nHard:\n9:\n0,0,0,0,0:\n{notes}\n;\n"
        );
        fs::write(&file, song).unwrap();
        let read = SongReader::default().read(&file).unwrap();
        let stats = read.charts[0].stats.as_option().unwrap();
        stats.mean_notes_per_second
    }

    #[test]
    fn library_ac39_the_average_is_from_the_first_step_to_the_last() {
        const QUARTERS: &str = "1000\n0100\n0010\n0001";
        const EMPTY: &str = "0000\n0000\n0000\n0000";
        const PLAIN: &str = "#BPMS:0=120;\n#STOPS:;";
        for (name, header, measures, expected) in [
            ("even", PLAIN, vec![QUARTERS; 4], Some(2.0)),
            (
                "a long intro and end",
                PLAIN,
                vec![EMPTY, EMPTY, QUARTERS, EMPTY],
                Some(2.0),
            ),
            // Seven steps after the first, in 5.5 seconds.
            (
                "a break",
                PLAIN,
                vec![QUARTERS, EMPTY, QUARTERS],
                Some(7.0 / 5.5),
            ),
            // Seven steps in 3.5 seconds and a stop of one.
            (
                "a stop",
                "#BPMS:0=120;\n#STOPS:4=1;",
                vec![QUARTERS; 2],
                Some(7.0 / 4.5),
            ),
            (
                "a jump is one",
                PLAIN,
                vec!["1001\n0110\n1001\n0110"],
                Some(2.0),
            ),
            (
                "mines do not count",
                PLAIN,
                vec!["M000\n1000\n0100\n000M"],
                Some(2.0),
            ),
            ("one step", PLAIN, vec!["1000\n0000\n0000\n0000"], None),
        ] {
            let found = mean(header, &measures);
            let is_right = match (found, expected) {
                (Some(found), Some(expected)) => (found - expected).abs() < 0.001,
                (found, expected) => found == expected,
            };
            assert!(is_right, "{name}: {found:?} and not {expected:?}");
        }
    }

    #[test]
    fn library_ac35_eighths_of_a_fast_song_are_stream_by_time() {
        for (steps, bpm, expected) in [
            (16, "0=120", [10, 10]),
            (8, "0=120", [0, 0]),
            (8, "0=239", [0, 0]),
            (8, "0=240", [0, 10]),
            (8, "0=300", [0, 10]),
            (4, "0=300", [0, 0]),
            // Only the last five measures are fast.
            (8, "0=150,20=300", [0, 5]),
        ] {
            let found = streams(steps, bpm);
            assert_eq!(found, expected.map(Some), "{steps} steps at {bpm}");
        }
    }
}
