//! Measures how far the steps of a song are from its sound, as DeadSync does with `null-or-die` (ADR-0051).

use std::{
    fmt,
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
};

use deadlib_audio_decode::{DecodeOptions, open_file};
use deadsync_rules::timing::TimingData;
use deadsync_simfile::song::{ParseSongOptions, parse_song_file};
use null_or_die_core::{
    BiasCfg, BiasKernel, BiasRuntime, KernelTarget, estimate_bias_with_beat_fn_reuse,
};

use crate::preview::timing;

/// Goes up when the same files can give another number, such as with a new version of `null-or-die`. Then all songs are measured
/// again.
pub const METHOD: u32 = 1;

/// The default options of DeadSync.
const OPTIONS: BiasCfg = BiasCfg {
    fingerprint_ms: 50.0,
    window_ms: 10.0,
    step_ms: 0.2,
    magic_offset_ms: 0.0,
    kernel_target: KernelTarget::Digest,
    kernel_type: BiasKernel::Rising,
    _full_spectrogram: false,
};
/// All of the music is in memory while it is measured, about 10 MB for each minute.
const MAX_MINUTES: usize = 30;

/// Why a song cannot be measured: the end of a sentence about its file, such as `has no music`.
#[derive(Debug, Clone, thiserror::Error)]
#[error("{0}")]
pub struct MeasureError(pub String);

/// How far the steps are from the sound.
#[derive(Debug, Clone, Copy)]
pub struct Measured {
    /// How long the steps are before the sound.
    pub bias_seconds: f64,
    /// How clear that is, from 0 to 1.
    pub confidence: f64,
}

/// The chart of a song that is measured: the first one with steps.
pub struct Measurable {
    timing: TimingData,
    /// The music that the game plays for it. Nothing if it has none.
    pub music: Option<PathBuf>,
}

impl fmt::Debug for Measurable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut shown = f.debug_struct("Measurable");
        shown.field("music", &self.music).finish_non_exhaustive()
    }
}

/// Finds what to measure in a simfile, or nothing if no chart has steps.
///
/// # Errors
///
/// If DeadSync cannot read it.
pub fn measurable(simfile: &Path) -> Result<Option<Measurable>, MeasureError> {
    let options = ParseSongOptions::new(Vec::new(), Vec::new(), Vec::new());
    let song = parse_song_file(simfile, &options, |_| 0.0);
    let song = song.map_err(|error| {
        MeasureError(format!("is not a simfile that DeadSync can read: {error}"))
    })?;
    let mut charts = song.charts.into_iter();
    let chart = charts.find(|chart| !chart.parsed_notes.is_empty());
    Ok(chart.map(|mut chart| Measurable {
        music: chart
            .music_path
            .take()
            .or(song.music_path)
            .map(PathBuf::from),
        timing: timing(&mut chart),
    }))
}

/// Measures the chart with this music, on one core.
///
/// # Errors
///
/// If the music cannot be decoded, or is too short or too long.
pub fn measure(chart: &Measurable, music: &Path) -> Result<Measured, MeasureError> {
    // A fault in a decoder must not stop all other songs.
    let measured = catch_unwind(AssertUnwindSafe(|| {
        let (rate, samples) = decode(music)?;
        #[expect(clippy::cast_precision_loss, reason = "DeadSync counts beats as `f32`")]
        let time = |beat| f64::from(chart.timing.get_time_for_beat(beat as f32));
        let mut memory = BiasRuntime::default();
        let found = estimate_bias_with_beat_fn_reuse(&samples, rate, &OPTIONS, &mut memory, time);
        found.map_err(|error| MeasureError(format!("cannot be measured: {error}")))
    }));
    let fault = |_| {
        Err(MeasureError(
            "cannot be measured: the decoder had a fault".to_owned(),
        ))
    };
    let found = measured.unwrap_or_else(fault)?;
    if !found.bias_ms.is_finite() || !found.confidence.is_finite() {
        return Err(MeasureError(
            "cannot be measured: it is too quiet or too short".to_owned(),
        ));
    }
    Ok(Measured {
        bias_seconds: found.bias_ms / 1000.0,
        confidence: found.confidence.clamp(0.0, 1.0),
    })
}

/// The music as the game plays it, with the loudest of its channels: the samples in each second, and the samples.
fn decode(music: &Path) -> Result<(u32, Vec<f32>), MeasureError> {
    let not_decoded = |error: Box<dyn std::error::Error + Send + Sync>| {
        MeasureError(format!("cannot be decoded: {error}"))
    };
    let options = DecodeOptions {
        mp3_gapless: false,
        mp3_info_silence: true,
    };
    let mut file = open_file(music, options).map_err(not_decoded)?;
    let most = file.sample_rate_hz as usize * 60 * MAX_MINUTES;
    if file.channels == 0 || most == 0 {
        return Err(MeasureError("has no sound".to_owned()));
    }
    let (mut packet, mut samples) = (Vec::new(), Vec::new());
    while file
        .reader
        .read_dec_packet_into(&mut packet)
        .map_err(not_decoded)?
    {
        let frames = packet.chunks_exact(file.channels);
        samples.extend(frames.filter_map(|frame| Some(f32::from(*frame.iter().max()?) / 32768.0)));
        if samples.len() > most {
            return Err(MeasureError(format!(
                "is longer than {MAX_MINUTES} minutes"
            )));
        }
    }
    if samples.is_empty() {
        return Err(MeasureError("has no sound".to_owned()));
    }
    Ok((file.sample_rate_hz, samples))
}
