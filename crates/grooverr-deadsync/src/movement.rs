//! What a chart plays like, from the feet that `rssp` works out (ADR-0043).

use std::collections::HashMap;

use grooverr_core::steps_type::from_simfile;
use grooverr_proto::v1::StepsType;
use movement_rating::{Landing, rate};
use rssp::{
    AnalysisOptions, AnalysisScratch, ChartSummary, Foot, PreparedAnalysis, RowAnnotation,
    analyze_prepared_in,
    timing::{is_judgable_at_beat, timing_data_from_segments},
};

/// Below it, the rating agrees less with the levels.
const LOWEST_RATING: f64 = 7.0;
/// From this part of hands on, a chart is most often for a keyboard.
const KEYBOARD_HAND_SHARE: f64 = 0.1;
/// The panels of `dance-single`, in the order of the columns.
const PANELS: [u8; 4] = [
    movement_rating::LEFT,
    movement_rating::DOWN,
    movement_rating::UP,
    movement_rating::RIGHT,
];

/// Finds the feet. It keeps its memory from one simfile to the next.
#[derive(Debug)]
pub struct FeetReader {
    analysis: PreparedAnalysis,
    scratch: AnalysisScratch,
}

impl Default for FeetReader {
    fn default() -> Self {
        Self {
            analysis: PreparedAnalysis::new(AnalysisOptions {
                compute_note_annotations: true,
                compute_tech_counts: false,
                compute_pattern_counts: false,
                ..AnalysisOptions::default()
            }),
            scratch: AnalysisScratch::default(),
        }
    }
}

impl FeetReader {
    /// Where the feet land in each `dance-single` chart, by its hash. Empty if `rssp` cannot read the simfile.
    pub fn read(&mut self, simfile: &[u8], extension: &str) -> HashMap<String, Vec<Landing>> {
        let read = analyze_prepared_in(simfile, extension, &self.analysis, &mut self.scratch);
        let charts = read.map_or_default(|simfile| simfile.charts);
        charts
            .into_iter()
            .filter(|chart| from_simfile(&chart.step_type_str) == StepsType::DANCE_SINGLE)
            .map(|chart| (chart.short_hash.clone(), landings(&chart)))
            .collect()
    }
}

/// The rating, if we can trust it.
#[must_use]
pub fn trusted_rating(landings: &[Landing], hand_share: Option<f64>) -> Option<f64> {
    if hand_share? >= KEYBOARD_HAND_SHARE {
        return None;
    }
    rate(landings).filter(|rating| rating.is_finite() && *rating >= LOWEST_RATING)
}

/// Where the feet land on the steps that the game judges, so not on those in a warp or a fake part.
///
/// `rssp` puts the arrows of a warp and the first step after it in one row if they have the same time, as the game does. So the
/// arrows of each step come from the simfile, and `rows` says only which foot takes them.
fn landings(chart: &ChartSummary) -> Vec<Landing> {
    let rows = chart.note_annotations.as_deref().unwrap_or_default();
    let segments = &chart.timing_segments;
    let timing = timing_data_from_segments(chart.chart_offset_seconds, 0.0, segments);
    let is_judged = |beat: f32| is_judgable_at_beat(&timing, f64::from(beat));
    let lines = chart.minimized_note_data.split(|byte| *byte == b'\n');
    let steps = lines.filter(|line| line.len() == PANELS.len());
    let steps = steps.zip(&chart.row_to_beat);
    let steps =
        steps.filter(|(step, beat)| step.iter().copied().any(is_arrow) && is_judged(**beat));
    let landings = steps.flat_map(|(step, beat)| {
        let before = rows.partition_point(|row| row.beat <= *beat);
        let row = before.checked_sub(1).map(|index| &rows[index]);
        let row = row.filter(|row| row.beat >= *beat || !is_judged(row.beat));
        row.map(|row| both_feet(row, step)).into_iter().flatten()
    });
    landings.filter(|landing| landing.panels != 0).collect()
}

/// A tap, or the start of a hold or a roll.
fn is_arrow(note: u8) -> bool {
    matches!(note, b'1' | b'2' | b'4')
}

fn both_feet(row: &RowAnnotation, step: &[u8]) -> [Landing; 2] {
    [
        (movement_rating::Foot::Left, [Foot::LeftHeel, Foot::LeftToe]),
        (
            movement_rating::Foot::Right,
            [Foot::RightHeel, Foot::RightToe],
        ),
    ]
    .map(|(foot, parts)| Landing {
        seconds: f64::from(row.second),
        foot,
        panels: panels(row, step, parts),
    })
}

/// The panels of the step that a part of the foot lands on. None if the foot stays where it is.
fn panels(row: &RowAnnotation, step: &[u8], parts: [Foot; 2]) -> u8 {
    let columns = PANELS.iter().zip(row.feet()).zip(step);
    columns
        .filter(|((_, part), note)| parts.contains(part) && is_arrow(**note))
        .fold(0, |panels, ((panel, _), _)| panels | panel)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rating of a chart with these rows again and again: 480 of them, eight each second.
    fn rating_of(kind: &str, rows: &[&str]) -> Option<f64> {
        let feet = FeetReader::default().read(simfile_of(kind, rows).as_bytes(), "sm");
        rate(feet.values().next()?)
    }

    const STREAM: &[&str] = &["1000", "0100", "0010", "0001"];

    fn simfile_of(kind: &str, rows: &[&str]) -> String {
        let rows = rows.iter().copied().cycle().take(480).collect::<Vec<_>>();
        let measures = rows.chunks(16).map(|measure| measure.join("\n"));
        let notes = measures.collect::<Vec<_>>().join("\n,\n");
        format!(
            "#TITLE:Song;\n#OFFSET:0;\n#BPMS:0=120;\n#STOPS:;\n#NOTES:\n{kind}:\n:\nHard:\n9:\n0,0,0,0,0:\n{notes}\n;\n"
        )
    }

    /// A jump is a slower stream of two feet, and a hold leaves all other arrows to one foot. Mines are not rated.
    #[test]
    fn steps_have_the_rating_of_their_movement() {
        for (name, rows, expected) in [
            ("stream", STREAM, 10.907),
            ("crossovers", &["1000", "0100", "0001", "0010"], 11.261),
            ("footswitches", &["1000", "0100", "0100", "0001"], 11.768),
            ("brackets", &["1100", "0011"], 13.286),
            ("jacks", &["1000", "1000", "0001", "0001"], 12.915),
            ("jumps", &["1001", "0000", "0110", "0000"], 10.907),
            ("holds", &["2000", "0100", "0010", "3001"], 13.963),
            ("mines", &["1000", "010M", "0010", "M001"], 10.907),
        ] {
            let rating = rating_of("dance-single", rows).unwrap();
            assert!((rating - expected).abs() < 0.001, "{name}: {rating}");
        }
    }

    /// The game jumps over a warp, so nobody steps on the arrows in it.
    #[test]
    fn arrows_in_a_warp_do_not_count() {
        let chart = |warps: &str, skipped: &str| {
            let stream = ["1000\n0100\n0010\n0001"; 4].join("\n");
            let before = [stream.as_str(); 10].join("\n,\n");
            let simfile = format!(
                "#VERSION:0.83;\n#TITLE:Song;\n#OFFSET:0;\n#BPMS:0=120;\n#STOPS:;\n#WARPS:{warps};\n#NOTEDATA:;\n\
                 #STEPSTYPE:dance-single;\n#DIFFICULTY:Hard;\n#METER:9;\n#NOTES:\n{before}\n{skipped},\n{before}\n;\n"
            );
            let feet = FeetReader::default().read(simfile.as_bytes(), "ssc");
            feet.into_values().next().unwrap()
        };
        let full = [",\n", &"1000\n0100\n0010\n0001\n".repeat(4)].concat();
        let without = chart("", "");
        let with = chart("40=4", &full);
        assert_eq!(with.len(), without.len());
        assert!((rate(&with).unwrap() - rate(&without).unwrap()).abs() < 0.01);

        // A warp on each beat of the first ten measures, over the second of its four steps.
        let warps = (0..40)
            .map(|beat| format!("{beat}.25=0.25"))
            .collect::<Vec<_>>();
        assert_eq!(chart(&warps.join(","), "").len(), without.len() - 40);
    }

    #[test]
    fn a_rating_that_we_cannot_trust_is_not_there() {
        let feet = FeetReader::default().read(simfile_of("DANCE_SINGLE", STREAM).as_bytes(), "sm");
        let stream = feet.values().next().unwrap();
        assert!(trusted_rating(stream, Some(0.099)).is_some());
        assert_eq!(trusted_rating(stream, Some(0.1)), None);
        assert_eq!(trusted_rating(stream, None), None);
        // At a quarter of the speed it is below 7.
        let slow = stream.iter().map(|landing| Landing {
            seconds: landing.seconds * 4.0,
            ..*landing
        });
        assert_eq!(trusted_rating(&slow.collect::<Vec<_>>(), Some(0.0)), None);
    }

    #[test]
    fn only_simfiles_for_one_pad_have_feet() {
        let feet = |simfile: &str| FeetReader::default().read(simfile.as_bytes(), "sm");
        assert!(feet("no simfile").is_empty());
        assert_eq!(rating_of("dance-double", &["10000000", "00000001"]), None);
    }
}
