//! When each beat is: the start, the tempo and the stops.

use std::collections::BTreeMap;

use crate::{DwiError, notes::ROWS_PER_BEAT, tags::Tag, write_tag};

#[derive(Debug, Default)]
pub(crate) struct Timing {
    /// How long the music plays before the first beat.
    gap_seconds: f64,
    /// The tempo from each row on.
    bpms: BTreeMap<u32, f64>,
    /// How many seconds each row lasts longer.
    stops: BTreeMap<u32, f64>,
    /// As in an `.sm`.
    display_bpm: Option<String>,
    sample_start_seconds: f64,
    sample_length_seconds: f64,
}

impl Timing {
    pub(crate) fn read(tags: &[Tag]) -> Result<Self, DwiError> {
        let mut timing = Self::default();
        let mut changes = BTreeMap::new();
        let mut sample_start = None;
        for tag in tags {
            let value = tag.param(0);
            match tag.name.as_str() {
                "GAP" => timing.gap_seconds = number(value, "a gap")? / 1000.0,
                "BPM" => {
                    timing.bpms.insert(0, tempo(value)?);
                }
                "CHANGEBPM" | "BPMCHANGE" => {
                    for (row, value) in list(value)? {
                        changes.insert(row, tempo(value)?);
                    }
                }
                "FREEZE" => {
                    for (row, value) in list(value)? {
                        let milliseconds = number(value, "a stop")?;
                        if milliseconds < 0.0 {
                            return Err(wrong(value, "a stop"));
                        }
                        timing.stops.insert(row, milliseconds / 1000.0);
                    }
                }
                "DISPLAYBPM" => timing.display_bpm = display_bpm(value),
                "SAMPLESTART" => sample_start = Some(tag),
                "SAMPLELENGTH" => {
                    let seconds = seconds(tag.params()).unwrap_or_default();
                    // Some files have seconds without a point, which look like milliseconds.
                    let is_too_short = seconds < 1.0;
                    timing.sample_length_seconds = if is_too_short {
                        seconds * 1000.0
                    } else {
                        seconds
                    };
                }
                _ => {}
            }
        }
        timing.bpms.append(&mut changes);
        if !timing.bpms.contains_key(&0) {
            return Err(DwiError("it has no tempo".to_owned()));
        }
        if let Some(tag) = sample_start {
            timing.sample_start_seconds = timing.sample_start(tag.params());
        }
        Ok(timing)
    }

    /// With a `+`, it counts from the first beat.
    fn sample_start(&self, params: &[String]) -> f64 {
        let mut params = params.to_vec();
        let after_gap = params.first_mut().is_some_and(|first| {
            let rest = first.strip_prefix('+').map(ToOwned::to_owned);
            rest.map(|rest| *first = rest).is_some()
        });
        let start = seconds(&params).unwrap_or_default();
        let gap = if after_gap { self.gap_seconds } else { 0.0 };
        (start + gap).max(0.0)
    }

    pub(crate) fn write(&self, sm: &mut String) {
        // Adding 0 makes 0 of -0.
        write_tag(sm, "OFFSET", &format!("{:.6}", 0.0 - self.gap_seconds));
        write_tag(sm, "BPMS", &pairs(&self.bpms));
        write_tag(sm, "STOPS", &pairs(&self.stops));
        write_tag(
            sm,
            "SAMPLESTART",
            &format!("{:.6}", self.sample_start_seconds),
        );
        let length = format!("{:.6}", self.sample_length_seconds);
        write_tag(sm, "SAMPLELENGTH", &length);
        if let Some(bpm) = &self.display_bpm {
            write_tag(sm, "DISPLAYBPM", bpm);
        }
    }
}

fn pairs(values: &BTreeMap<u32, f64>) -> String {
    let pairs = values.iter().map(|(row, value)| {
        let beat = f64::from(*row) / f64::from(ROWS_PER_BEAT);
        format!("{beat:.6}={value:.6}")
    });
    pairs.collect::<Vec<_>>().join(",")
}

/// Such as `64=109.1,96=108.7`. A place is counted in sixteenths of a measure, and given as a row.
fn list(value: &str) -> Result<Vec<(u32, &str)>, DwiError> {
    let entries = value.split(',').map(str::trim);
    let entries = entries.filter(|entry| !entry.is_empty());
    let entries = entries.map(|entry| {
        let not_a_change = || wrong(entry, "a change of the tempo or a stop");
        let (place, value) = entry.split_once('=').ok_or_else(not_a_change)?;
        let row = number(place, "a place")? * f64::from(ROWS_PER_BEAT) / 4.0;
        if !(0.0..=f64::from(u32::MAX)).contains(&row) {
            return Err(not_a_change());
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the range is checked"
        )]
        let row = row.round() as u32;
        Ok((row, value.trim()))
    });
    entries.collect()
}

fn tempo(value: &str) -> Result<f64, DwiError> {
    let bpm = number(value, "a tempo")?;
    if bpm > 0.0 {
        Ok(bpm)
    } else {
        Err(wrong(value, "a tempo"))
    }
}

fn number(value: &str, what: &str) -> Result<f64, DwiError> {
    finite(value).ok_or_else(|| wrong(value, what))
}

fn finite(value: &str) -> Option<f64> {
    let number = value.trim().parse::<f64>().ok()?;
    number.is_finite().then_some(number)
}

fn wrong(value: &str, what: &str) -> DwiError {
    DwiError(format!("`{value}` is not {what}"))
}

/// `5230` is in milliseconds, `5.23` in seconds, and `0:05.23` in minutes and seconds.
fn seconds(params: &[String]) -> Option<f64> {
    if let [value] = params {
        let number = finite(value)?;
        return Some(if value.contains('.') {
            number
        } else {
            number / 1000.0
        });
    }
    params
        .iter()
        .try_fold(0.0, |sum, part| Some(sum * 60.0 + finite(part)?))
}

/// One number, two as `75..150`, or `*` for changing ones. Only for show, so anything else is left out.
fn display_bpm(value: &str) -> Option<String> {
    if value == "*" {
        return Some("*".to_owned());
    }
    let (min, max) = value.split_once("..").unwrap_or((value, value));
    let (min, max) = (finite(min)?, finite(max)?);
    Some(format!("{min:.6}:{max:.6}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tags;

    fn written(dwi: &str) -> Vec<String> {
        let mut sm = String::new();
        let tags = tags::read(&format!("#BPM:120;{dwi}"));
        Timing::read(&tags).unwrap().write(&mut sm);
        sm.lines().map(ToOwned::to_owned).collect()
    }

    fn has(dwi: &str, line: &str) {
        let lines = written(dwi);
        assert!(lines.iter().any(|own| own == line), "{dwi}: {lines:?}");
    }

    #[test]
    fn tempo_and_stops_are_at_their_beat() {
        has("", "#OFFSET:0.000000;");
        has("#GAP:1500;", "#OFFSET:-1.500000;");
        // The tempo from the start can come after the changes.
        has(
            "#CHANGEBPM:64=109.1,6=60,;#BPMCHANGE:8=90;",
            "#BPMS:0.000000=120.000000,1.500000=60.000000,2.000000=90.000000,16.000000=109.100000;",
        );
        // A third of a beat is on a row, also if the file has rounded it.
        has("#FREEZE:840.667=36.5;", "#STOPS:210.166667=0.036500;");
    }

    #[test]
    fn the_sample_has_several_forms() {
        has("#SAMPLESTART:5230;", "#SAMPLESTART:5.230000;");
        has("#SAMPLESTART:5.23;", "#SAMPLESTART:5.230000;");
        has("#SAMPLESTART:1:05.23;", "#SAMPLESTART:65.230000;");
        has("#GAP:1000;#SAMPLESTART:+5.23;", "#SAMPLESTART:6.230000;");
        has("#SAMPLELENGTH:12000;", "#SAMPLELENGTH:12.000000;");
        has("#SAMPLELENGTH:12;", "#SAMPLELENGTH:12.000000;");
    }

    #[test]
    fn the_tempo_to_show_has_several_forms() {
        has("#DISPLAYBPM:*;", "#DISPLAYBPM:*;");
        has("#DISPLAYBPM:150;", "#DISPLAYBPM:150.000000:150.000000;");
        has("#DISPLAYBPM:75..150;", "#DISPLAYBPM:75.000000:150.000000;");
        assert_eq!(written("#DISPLAYBPM:fast;"), written(""));
    }

    #[test]
    fn a_wrong_change_is_an_error() {
        for dwi in [
            "#FREEZE:4;",
            "#FREEZE:4=-1;",
            "#CHANGEBPM:-4=100;",
            "#CHANGEBPM:4=0;",
            "#GAP:x;",
        ] {
            let tags = tags::read(&format!("#BPM:120;{dwi}"));
            Timing::read(&tags).unwrap_err();
        }
    }
}
