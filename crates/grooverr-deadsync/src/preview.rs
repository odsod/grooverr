//! Reads the notes of a simfile for the chart preview.

use std::path::Path;
use std::{fs, mem};

use deadsync_chart::notes::step_type_lanes;
use deadsync_rules::timing::{BeatTimeCache, TimingData};
use deadsync_simfile::cache::{
    CachedChartPayload, CachedNoteType, CachedParsedNote, SerializableChartData,
    build_gameplay_chart_from_payload,
};
use deadsync_simfile::song::ParseSongOptions;
use grooverr_core::steps_type;
use grooverr_proto::v1::{
    Steps,
    steps::{self, note},
};

use crate::song::{ReadError, count, difficulty};

/// The denominators of the quantization buckets in DeadSync, in its index order.
const QUANTIZATION: &[i32] = &[4, 8, 12, 16, 24, 32, 48, 64, 192];

/// Reads every playable chart of a simfile, with its notes timed from the start of the music.
///
/// The steps are in the order of their level, difficulty, steps type and place in the file.
///
/// # Errors
///
/// If the file cannot be opened, or DeadSync cannot read it.
pub fn read_preview(simfile: &Path) -> Result<Vec<Steps>, ReadError> {
    let not_readable = |reason: String| ReadError::Content {
        file: simfile.to_owned(),
        reason,
    };
    let bytes = fs::read(simfile).map_err(|source| ReadError::File {
        file: simfile.to_owned(),
        source,
    })?;
    let extension = simfile
        .extension()
        .and_then(|name| name.to_str())
        .unwrap_or("");
    let extension = extension.strip_prefix('.').unwrap_or(extension);
    let options = ParseSongOptions::new(Vec::new(), Vec::new(), Vec::new());
    let parsed = deadsync_simfile::song::parse_song_bytes(
        &bytes,
        extension,
        Path::new(""),
        &options,
        |_| 0.0,
    )
    .map_err(not_readable)?;
    let mut steps = parsed
        .charts
        .into_iter()
        .enumerate()
        .map(|(position, chart)| (chart_steps(chart), position))
        .collect::<Vec<_>>();
    steps.sort_by(|(left, left_position), (right, right_position)| {
        let key = |steps: &Steps| {
            (
                steps.level.unwrap_or_default(),
                steps.difficulty.map_or_default(|value| value.to_i32()),
                steps.steps_type.map_or_default(|value| value.to_i32()),
            )
        };
        key(left)
            .cmp(&key(right))
            .then_with(|| left_position.cmp(right_position))
    });
    Ok(steps.into_iter().map(|(steps, _)| steps).collect())
}

/// When each beat of a chart is, in the time of its music. It takes that out of the chart.
pub(crate) fn timing(chart: &mut SerializableChartData) -> TimingData {
    let payload = CachedChartPayload {
        offset: chart.offset,
        notes: Vec::new(),
        parsed_notes: Vec::new(),
        row_to_beat: mem::take(&mut chart.row_to_beat),
        timing_segments: mem::take(&mut chart.timing_segments),
        chart_attacks: chart.chart_attacks.take(),
    };
    build_gameplay_chart_from_payload(payload, 0.0).timing
}

fn chart_steps(mut chart: SerializableChartData) -> Steps {
    let steps_type = steps_type::from_simfile(&chart.chart_type);
    let difficulty = difficulty(&chart.difficulty);
    let level = count(chart.meter);
    let lanes = step_type_lanes(&chart.chart_type);
    let column_count = i32::try_from(lanes).unwrap_or(i32::MAX);
    let path = format!("charts/{}", chart.short_hash);
    let timing = timing(&mut chart);
    let timed = timed_notes(&timing, &chart.parsed_notes, lanes);
    let beats = beat_times(&timing, &chart.parsed_notes);
    Steps {
        chart: Some(path),
        steps_type: Some(steps_type.into()),
        difficulty: Some(difficulty.into()),
        level: Some(level),
        column_count: Some(column_count),
        notes: timed,
        beat_offsets_seconds: beats,
        ..Steps::default()
    }
}

fn timed_notes(timing: &TimingData, notes: &[CachedParsedNote], lanes: usize) -> Vec<steps::Note> {
    let mut cursor =
        (notes.len() >= 16 && timing.supports_row_time_cache()).then(|| BeatTimeCache::new(timing));
    let mut timed = Vec::with_capacity(notes.len());
    for note in notes {
        if usize::from(note.column) >= lanes {
            continue;
        }
        let row = usize::try_from(note.row_index).unwrap_or(usize::MAX);
        let Some(beat) = timing.get_beat_for_row(row) else {
            continue;
        };
        if timing.is_warp_at_beat(beat) {
            continue;
        }
        let time_ns = match cursor.as_mut() {
            Some(cursor) => timing.get_time_for_beat_ns_cached(beat, cursor),
            None => timing.get_time_for_beat_ns(beat),
        };
        let start = seconds(time_ns);
        let kind = note_type(note.note_type);
        let fake = note.note_type == CachedNoteType::Fake || timing.is_fake_at_beat(beat);
        let end = matches!(kind, note::Type::HOLD | note::Type::ROLL).then(|| {
            note.tail_row_index
                .map(|row| usize::try_from(row).unwrap_or(usize::MAX))
                .and_then(|row| timing.get_beat_for_row(row))
                .map_or(start, |tail_beat| {
                    seconds(timing.get_time_for_beat_ns(tail_beat))
                })
        });
        timed.push(steps::Note {
            r#type: Some(kind.into()),
            start_offset_seconds: Some(start),
            end_offset_seconds: end,
            column: Some(i32::from(note.column)),
            quantization: Some(quantization_from_beat(beat)),
            fake: Some(fake),
            ..steps::Note::default()
        });
    }
    timed.sort_by(|left, right| {
        let left = left.start_offset_seconds.unwrap_or_default();
        let right = right.start_offset_seconds.unwrap_or_default();
        left.total_cmp(&right)
    });
    timed
}

/// The time of each beat, up to the first one after the last note.
fn beat_times(timing: &TimingData, notes: &[CachedParsedNote]) -> Vec<f64> {
    let last = notes
        .iter()
        .flat_map(|note| [Some(note.row_index), note.tail_row_index])
        .flatten()
        .filter_map(|row| timing.get_beat_for_row(usize::try_from(row).ok()?))
        .fold(0.0, f32::max);
    (0..=u16::MAX)
        .map(f32::from)
        .take_while(|beat| *beat <= last + 1.0)
        .map(|beat| seconds(timing.get_time_for_beat_ns(beat)))
        .collect()
}

fn note_type(note: CachedNoteType) -> note::Type {
    match note {
        CachedNoteType::Tap | CachedNoteType::Fake => note::Type::TAP,
        CachedNoteType::Hold => note::Type::HOLD,
        CachedNoteType::Roll => note::Type::ROLL,
        CachedNoteType::Mine => note::Type::MINE,
        CachedNoteType::Lift => note::Type::LIFT,
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "a song lasts much less than 104 days, where f64 is exact to the nanosecond"
)]
fn seconds(nanoseconds: i64) -> f64 {
    nanoseconds as f64 * 1e-9
}

/// The quantization denominator for a beat, as DeadSync shows it.
#[expect(
    clippy::cast_possible_truncation,
    reason = "the rounding and saturating cast are what DeadSync does"
)]
fn quantization_from_beat(beat: f32) -> i32 {
    let scaled = f64::from(beat * 48.0);
    let row = (scaled + 0.5_f64.copysign(scaled)) as i32;
    let index = match row.rem_euclid(48) {
        0 => 0,
        row if row % 24 == 0 => 1,
        row if row % 16 == 0 => 2,
        row if row % 12 == 0 => 3,
        row if row % 8 == 0 => 4,
        row if row % 6 == 0 => 5,
        row if row % 4 == 0 => 6,
        row if row % 3 == 0 => 7,
        _ => 8,
    };
    QUANTIZATION[usize::try_from(index).unwrap_or(0)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warps_skip_notes_and_keep_fakes() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("song.ssc");
        fs::write(
            &file,
            "#VERSION:0.83;\n#TITLE:Warp;\n#MUSIC:song.wav;\n#OFFSET:0;\n#BPMS:0=120;\n\
             #WARPS:1=1;\n#NOTEDATA:;\n#STEPSTYPE:dance-single;\n#DIFFICULTY:Hard;\n#METER:7;\n\
             #NOTES:\n1000\n0000\nF000\n0000\n;\n",
        )
        .unwrap();
        let steps = read_preview(&file).unwrap();
        let notes = &steps[0].notes;
        assert_eq!(notes.len(), 2);
        assert_eq!([notes[0].fake, notes[1].fake], [Some(false), Some(true)]);
        let starts = notes
            .iter()
            .map(|note| note.start_offset_seconds.unwrap())
            .collect::<Vec<_>>();
        assert!((starts[0] - 0.0).abs() < 1e-6, "{starts:?}");
        assert!((starts[1] - 0.5).abs() < 1e-6, "{starts:?}");
    }

    #[test]
    fn quantization_uses_deadsync_buckets() {
        for (beat, expected) in [
            (0.0, 4),
            (0.5, 8),
            (1.0 / 3.0, 12),
            (0.25, 16),
            (1.0 / 6.0, 24),
            (0.125, 32),
            (1.0 / 12.0, 48),
            (1.0 / 16.0, 64),
            (1.0 / 48.0, 192),
        ] {
            assert_eq!(quantization_from_beat(beat), expected, "{beat}");
        }
    }
}
