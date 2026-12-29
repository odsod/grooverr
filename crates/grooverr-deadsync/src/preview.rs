//! Reads the notes of a simfile for the chart preview.

use std::fs;
use std::path::Path;

use deadsync_chart::notes::step_type_lanes;
use deadsync_rules::timing::BeatTimeCache;
use deadsync_simfile::cache::{
    CachedChartPayload, CachedNoteType, build_gameplay_chart_from_payload,
};
use deadsync_simfile::song::ParseSongOptions;
use grooverr_core::steps_type;
use grooverr_proto::v1::{Steps, steps::{self, note}};

use crate::song::{ReadError, count, difficulty};

/// The denominators of the quantization buckets in DeadSync, in its index order.
const QUANTIZATION: [i32; 9] = [4, 8, 12, 16, 24, 32, 48, 64, 192];

/// Reads every playable chart of a simfile, with its notes timed from the start of the music.
///
/// `offset_delta_seconds` is added to every `#OFFSET`, such as to show a song in its true sync. The
/// returned steps are in the order of their level, difficulty, steps type and place in the file.
///
/// # Errors
///
/// If the file cannot be opened, or DeadSync cannot read it.
pub fn read_preview(
    simfile: &Path,
    offset_delta_seconds: f64,
) -> Result<Vec<Steps>, ReadError> {
    let not_readable = |reason: String| ReadError::Content {
        file: simfile.to_owned(),
        reason,
    };
    let bytes = fs::read(simfile).map_err(|source| ReadError::File {
        file: simfile.to_owned(),
        source,
    })?;
    let extension = simfile.extension().and_then(|name| name.to_str()).unwrap_or("");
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

    let mut steps = Vec::with_capacity(parsed.charts.len());
    for (position, chart) in parsed.charts.into_iter().enumerate() {
        let steps_type = steps_type::from_simfile(&chart.chart_type);
        let difficulty = difficulty(&chart.difficulty);
        let level = count(chart.meter);
        let column_count = i32::try_from(step_type_lanes(&chart.chart_type))
            .unwrap_or(i32::MAX);
        let path = format!("charts/{}", chart.short_hash);
        let notes = chart
            .parsed_notes
            .iter()
            .filter(|note| usize::from(note.column) < usize::try_from(column_count).unwrap_or(0))
            .map(|note| ParsedNote {
                column: i32::from(note.column),
                kind: match note.note_type {
                    CachedNoteType::Tap => note::Type::TAP,
                    CachedNoteType::Hold => note::Type::HOLD,
                    CachedNoteType::Roll => note::Type::ROLL,
                    CachedNoteType::Mine => note::Type::MINE,
                    CachedNoteType::Lift => note::Type::LIFT,
                    CachedNoteType::Fake => note::Type::FAKE,
                },
                row: usize::try_from(note.row_index).unwrap_or(usize::MAX),
                tail: note
                    .tail_row_index
                    .map(|row| usize::try_from(row).unwrap_or(usize::MAX)),
            })
            .collect::<Vec<_>>();
        let payload = CachedChartPayload {
            offset: (f64::from(chart.offset) + offset_delta_seconds) as f32,
            notes: chart.notes,
            parsed_notes: chart.parsed_notes,
            row_to_beat: chart.row_to_beat,
            timing_segments: chart.timing_segments,
            chart_attacks: chart.chart_attacks,
        };
        let gameplay = build_gameplay_chart_from_payload(payload, 0.0);
        let timing = &gameplay.timing;
        let mut cursor = (notes.len() >= 16 && timing.supports_row_time_cache())
            .then(|| BeatTimeCache::new(timing));
        let mut timed = Vec::with_capacity(notes.len());
        for note in notes {
            let Some(beat) = timing.get_beat_for_row(note.row) else {
                continue;
            };
            let time_ns = match cursor.as_mut() {
                Some(cursor) => timing.get_time_for_beat_ns_cached(beat, cursor),
                None => timing.get_time_for_beat_ns(beat),
            };
            let start = (time_ns as f64 * 1e-9).max(0.0);
            let end = matches!(note.kind, note::Type::HOLD | note::Type::ROLL).then(|| {
                note.tail
                    .and_then(|row| timing.get_beat_for_row(row))
                    .map_or(start, |tail_beat| {
                        (timing.get_time_for_beat_ns(tail_beat) as f64 * 1e-9).max(start)
                    })
            });
            let quantization = quantization_from_beat(beat);
            timed.push(steps::Note {
                r#type: Some(note.kind.into()),
                start_offset_seconds: Some(start),
                end_offset_seconds: end,
                column: Some(note.column),
                quantization: Some(quantization),
                ..steps::Note::default()
            });
        }
        timed.sort_by(|left, right| {
            let left = left.start_offset_seconds.unwrap_or_default();
            let right = right.start_offset_seconds.unwrap_or_default();
            left.total_cmp(&right)
        });
        steps.push((Steps {
            chart: Some(path),
            steps_type: Some(steps_type.into()),
            difficulty: Some(difficulty.into()),
            level: Some(level),
            column_count: Some(column_count),
            notes: timed,
            ..Steps::default()
        }, position));
    }
    steps.sort_by(|(left, left_position), (right, right_position)| {
        let key = |steps: &Steps| {
            (
                steps.level.unwrap_or_default(),
                steps.difficulty.map(|value| value.to_i32()).unwrap_or_default(),
                steps.steps_type.map(|value| value.to_i32()).unwrap_or_default(),
            )
        };
        key(left)
            .cmp(&key(right))
            .then_with(|| left_position.cmp(right_position))
    });
    Ok(steps.into_iter().map(|(steps, _)| steps).collect())
}

struct ParsedNote {
    row: usize,
    column: i32,
    kind: note::Type,
    tail: Option<usize>,
}

/// The quantization denominator for a beat, as DeadSync shows it.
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
