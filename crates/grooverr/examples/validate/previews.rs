//! The previews of a real library, against the game.

use std::time::{Duration, Instant};

use anyhow::anyhow;
use connectrpc::CodecFormat;
use deadsync_judge::{JudgedChart, JudgedNote, NoteType};
use futures_util::{StreamExt, TryStreamExt, stream};
use grooverr_proto::v1::{
    SongPreview, Steps,
    steps::{Note, note::Type},
};
use protovalidate_buffa::Validate;
use reqwest::header::{ACCEPT_ENCODING, RANGE};
use serde_json::json;

use crate::{by_name, support::Client, within};

/// So many songs at the same time.
const AT_ONCE: usize = 16;
/// Both use the same code and 64 bits, but add the correction of the sync at another place.
const TIME_SLACK: f64 = 0.000_002;
/// The schema has 0 for a note that is before the music, and says that it is no more than this.
const A_FEW_MILLISECONDS: f64 = 0.05;
/// So many of the slowest are measured again, one by one.
const SLOWEST: usize = 100;
/// The part of the music that a browser needs to start.
const FIRST_MUSIC: &str = "bytes=0-262143";
/// A slow Wi-Fi of a home: 5 MB in a second.
const BYTES_IN_A_MICROSECOND: u64 = 5;

/// A song, and its place in what the judge gave.
pub struct Place {
    pub path: String,
    pub pack: usize,
    pub song: usize,
    /// For the report.
    pub simfile: String,
}

#[derive(Default)]
struct Compared {
    path: String,
    took: Duration,
    charts: usize,
    notes: usize,
    in_warps: usize,
    /// Holds, rolls, mines and lifts that do not count. The schema cannot say it of them.
    not_said: usize,
    /// How long before the music the first note is, in seconds.
    before: f64,
    differences: Vec<String>,
}

/// All notes of all charts. Gives the paths of the songs, the slowest first.
pub async fn preview_ac1_notes_as_in_the_game(
    client: &Client,
    places: Vec<Place>,
    differences: &mut Vec<String>,
) -> anyhow::Result<Vec<String>> {
    let start = Instant::now();
    let songs = stream::iter(places).map(|place| {
        let song = tokio::spawn(compare(client.clone(), place));
        async { song.await? }
    });
    let mut songs = songs
        .buffer_unordered(AT_ONCE)
        .try_collect::<Vec<Compared>>()
        .await?;
    let sum = |count: fn(&Compared) -> usize| songs.iter().map(count).sum::<usize>();
    println!(
        "Previews: {} songs, {} charts, {} notes in {:.1?}",
        songs.len(),
        sum(|song| song.charts),
        sum(|song| song.notes),
        start.elapsed()
    );
    println!(
        "In a warp, so not in a preview: {} notes",
        sum(|song| song.in_warps)
    );
    println!(
        "Fakes that are no tap, which a preview does not say: {}",
        sum(|song| song.not_said)
    );
    let early = songs.iter().filter(|song| song.before > A_FEW_MILLISECONDS);
    let early = early.count();
    let most = songs.iter().map(|song| song.before).fold(0.0, f64::max);
    println!(
        "Songs with a note clearly before the music, where a preview says 0: {early}, at most {most:.3} s"
    );
    for song in &mut songs {
        differences.append(&mut song.differences);
    }
    songs.sort_by_key(|song| std::cmp::Reverse(song.took));
    Ok(songs.into_iter().map(|song| song.path).collect())
}

async fn compare(client: Client, place: Place) -> anyhow::Result<Compared> {
    let start = Instant::now();
    let request = json!({"path": format!("{}/preview", place.path)});
    let ours = client.call("GetSongPreview", request).await;
    let ours = ours.map_err(|error| anyhow!("{}: {error:?}", place.simfile))?;
    let mut compared = Compared {
        took: start.elapsed(),
        path: place.path,
        ..Compared::default()
    };
    let ours = serde_json::from_value::<SongPreview>(ours)?;
    if let Err(error) = ours.validate() {
        let first = error
            .violations
            .first()
            .map(|broken| broken.rule_id.to_string());
        compared
            .differences
            .push(format!("Rule: {}: {first:?}", place.simfile));
    }
    let theirs = tokio::task::spawn_blocking(move || deadsync_judge::notes(place.pack, place.song));
    let mut theirs = theirs.await??;
    for steps in &ours.steps {
        compared.charts += 1;
        compared.notes += steps.notes.len();
        let name = format!(
            "{}: {:?} {:?}",
            place.simfile, steps.difficulty, steps.level
        );
        let Some(chart) = theirs.iter().position(|(chart, _)| is_same(steps, chart)) else {
            let difference = format!("Only the preview has {name}");
            compared.differences.push(difference);
            continue;
        };
        let (_, theirs) = theirs.remove(chart);
        compared.in_warps += theirs.iter().filter(|note| note.warped).count();
        let not_said = |note: &&JudgedNote| note.fake && note.kind != NoteType::Tap;
        compared.not_said += theirs.iter().filter(not_said).count();
        let first = theirs.iter().filter(|note| !note.warped);
        let first = first.map(|note| note.start_seconds).fold(0.0, f64::min);
        compared.before = compared.before.max(-first);
        let (ours, theirs) = (our_notes(&steps.notes), their_notes(&theirs));
        if ours.len() != theirs.len() {
            let (ours, theirs) = (ours.len(), theirs.len());
            let difference = format!("Other notes: {name}: {ours}, {theirs}");
            compared.differences.push(difference);
        } else if let Some((ours, theirs)) = ours
            .iter()
            .zip(&theirs)
            .find(|(ours, theirs)| !ours.is_like(theirs))
        {
            let difference = format!("Another note: {name}: {ours:?}, {theirs:?}");
            compared.differences.push(difference);
        }
    }
    for (chart, _) in theirs {
        let difference = format!("No preview: {}: {chart:?}", place.simfile);
        compared.differences.push(difference);
    }
    Ok(compared)
}

fn is_same(ours: &Steps, theirs: &JudgedChart) -> bool {
    ours.chart == Some(format!("charts/{}", theirs.hash))
        && ours.steps_type.and_then(|value| value.as_known()) == by_name(&theirs.steps_type)
        && ours.difficulty.and_then(|value| value.as_known()) == by_name(&theirs.difficulty)
        && ours.level == Some(theirs.level.cast_signed())
}

/// What a preview says of a note.
#[derive(Debug)]
struct Shown {
    start: f64,
    column: i32,
    kind: Option<Type>,
    end: Option<f64>,
}

impl Shown {
    fn is_like(&self, other: &Self) -> bool {
        let near = |one: f64, other: f64| (one - other).abs() < TIME_SLACK;
        let same_end = match (self.end, other.end) {
            (Some(one), Some(other)) => near(one, other),
            (one, other) => one == other,
        };
        (self.column, self.kind) == (other.column, other.kind)
            && near(self.start, other.start)
            && same_end
    }
}

fn our_notes(notes: &[Note]) -> Vec<Shown> {
    let notes = notes.iter().map(|note| Shown {
        start: note.start_offset_seconds.unwrap_or(f64::NAN),
        column: note.column.unwrap_or(-1),
        kind: note.r#type.and_then(|value| value.as_known()),
        end: note.end_offset_seconds,
    });
    in_order(notes.collect())
}

/// The schema has no time before the music, and no note that the game jumps over.
fn their_notes(notes: &[JudgedNote]) -> Vec<Shown> {
    let notes = notes.iter().filter(|note| !note.warped).map(|note| {
        let start = note.start_seconds.max(0.0);
        Shown {
            start,
            column: i32::try_from(note.column).unwrap_or(i32::MAX),
            kind: Some(match note.kind {
                NoteType::Tap if note.fake => Type::FAKE,
                NoteType::Tap | NoteType::Fake => Type::TAP,
                NoteType::Hold => Type::HOLD,
                NoteType::Roll => Type::ROLL,
                NoteType::Mine => Type::MINE,
                NoteType::Lift => Type::LIFT,
            }),
            end: note.end_seconds.map(|end| end.max(start)),
        }
    });
    in_order(notes.collect())
}

fn in_order(mut notes: Vec<Shown>) -> Vec<Shown> {
    notes.sort_by(|one, other| {
        let by_time = one.start.total_cmp(&other.start);
        by_time.then(one.column.cmp(&other.column))
    });
    notes
}

/// From the click until the notes and the first of the music are there. Drawing is the work of the browser.
pub async fn preview_ac3_starts_in_a_second(
    client: &Client,
    slowest_first: &[String],
    differences: &mut Vec<String>,
) -> anyhow::Result<()> {
    // As a browser asks.
    let for_notes = client.with(ACCEPT_ENCODING, "gzip");
    let for_music = client.with(RANGE, FIRST_MUSIC);
    let mut worst = (Duration::ZERO, String::new());
    for path in slowest_first.iter().take(SLOWEST) {
        let start = Instant::now();
        let request = json!({"path": format!("{path}/preview")}).to_string();
        let preview = for_notes
            .send_bytes("GetSongPreview", CodecFormat::Json, request.into())
            .await;
        // A song without music has only a short error here.
        let music = for_music.get(&format!("/media/{path}/audio")).await;
        let bytes = preview.len() + music.bytes().await?.len();
        let network = Duration::from_micros(u64::try_from(bytes)? / BYTES_IN_A_MICROSECOND);
        let took = start.elapsed() + network;
        worst = worst.max((took, format!("{path}, {bytes} bytes")));
    }
    let what = format!("Start of the slowest preview, {}", worst.1);
    within(&what, worst.0, Duration::from_secs(1), differences);
    Ok(())
}
