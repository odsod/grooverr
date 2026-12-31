//! Reads the local score files of a profile, as DeadSync does.

use std::{
    fs, io,
    io::Read,
    path::{Path, PathBuf},
};

use buffa_types::google::protobuf::Timestamp;
use deadsync_score::{
    LocalScoreHeader, ScoreProfilePaths, cached_score_from_local_header, decode_local_score_header,
    parse_score_file_name,
};
use grooverr_proto::v1::{
    Score,
    score::{Grade, Judgments, Played, Type},
};

/// One score file that cannot be read.
#[derive(Debug, thiserror::Error)]
pub enum ReadError {
    /// The file cannot be opened or read.
    #[error("{file} cannot be read: {source}")]
    File {
        /// The score file.
        file: PathBuf,
        /// What the system says.
        source: io::Error,
    },
    /// The file is not a score file of DeadSync, or not one that the schema allows.
    #[error("{file} is not a score that DeadSync can read: {reason}")]
    Content {
        /// The score file.
        file: PathBuf,
        /// What is wrong.
        reason: String,
    },
}

/// The folder of the local scores of a profile.
#[must_use]
pub fn local_dir(profile: &Path) -> PathBuf {
    ScoreProfilePaths::new(profile).local_dir()
}

/// Where the game keeps the best scores. If it is not there, the game makes it from the score files.
#[must_use]
pub fn index_file(profile: &Path) -> PathBuf {
    ScoreProfilePaths::new(profile).local_index_path()
}

/// Finds the score files under `scores/local`, with the hash and the time of the play in their names.
///
/// # Errors
///
/// If the folder is there and cannot be read.
pub fn scan_score_files(folder: &Path) -> io::Result<Vec<(String, i64, PathBuf)>> {
    if !folder.is_dir() {
        return Ok(Vec::new());
    }
    let mut found = Vec::new();
    for path in files(folder, true)? {
        let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
            continue;
        };
        let Some((hash, played_at_ms)) = parse_score_file_name(name) else {
            continue;
        };
        found.push((hash.to_owned(), played_at_ms, path));
    }
    found.sort_by(|left, right| left.2.cmp(&right.2));
    Ok(found)
}

/// The score files in a folder, and in the folders directly below it, as DeadSync's store accepts them.
fn files(folder: &Path, descend: bool) -> io::Result<Vec<PathBuf>> {
    let entries = match fs::read_dir(folder) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        entries => entries?,
    };
    let mut found = Vec::new();
    for entry in entries {
        let entry = entry?;
        let path = entry.path();
        let kind = entry.file_type()?;
        if kind.is_file() || kind.is_symlink() && path.is_file() {
            found.push(path);
        } else if descend && (kind.is_dir() || kind.is_symlink() && path.is_dir()) {
            found.extend(files(&path, false)?);
        }
    }
    Ok(found)
}

/// Reads the header of one local score file into a score. Only the first 1024 bytes are read.
///
/// # Errors
///
/// If the file cannot be read, or its name or header is not valid.
pub fn read_score_header(path: &Path, hash: &str, played_at_ms: i64) -> Result<Score, ReadError> {
    let kind = kind_of(hash).ok_or_else(|| ReadError::Content {
        file: path.to_owned(),
        reason: format!("`{hash}` is not a chart hash or a course hash"),
    })?;
    let mut file = fs::File::open(path).map_err(|source| ReadError::File {
        file: path.to_owned(),
        source,
    })?;
    let mut bytes = Vec::with_capacity(1024);
    file.by_ref()
        .take(1024)
        .read_to_end(&mut bytes)
        .map_err(|source| ReadError::File {
            file: path.to_owned(),
            source,
        })?;
    let header = decode_local_score_header(&bytes).ok_or_else(|| ReadError::Content {
        file: path.to_owned(),
        reason: "the header cannot be decoded".to_owned(),
    })?;
    score(path, hash, kind, played_at_ms, &header)
}

fn kind_of(hash: &str) -> Option<Type> {
    let is_hex = |text: &str| {
        text.len() == 16
            && text
                .bytes()
                .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    };
    if is_hex(hash) {
        Some(Type::CHART)
    } else if hash.strip_prefix("course-").is_some_and(is_hex) {
        Some(Type::COURSE)
    } else {
        None
    }
}

fn score(
    path: &Path,
    hash: &str,
    kind: Type,
    played_at_ms: i64,
    header: &LocalScoreHeader,
) -> Result<Score, ReadError> {
    let invalid = |reason: String| ReadError::Content {
        file: path.to_owned(),
        reason,
    };
    let percent = header.score_percent * 100.0;
    check_percent("score", percent).map_err(invalid)?;
    check_percent("EX score", header.ex_score_percent).map_err(invalid)?;
    check_percent("hard EX score", header.hard_ex_score_percent).map_err(invalid)?;
    let rate = f64::from(header.music_rate);
    if !rate.is_finite() || rate <= 0.0 {
        return Err(invalid(format!("the music rate is {rate}")));
    }
    let fail = header.fail_time.map(f64::from);
    if let Some(fail) = fail
        && (!fail.is_finite() || fail < 0.0)
    {
        return Err(invalid(format!("the time of the fail is {fail}")));
    }
    let cached = cached_score_from_local_header(header);
    let grade = grade(cached.grade);
    let passed = grade != Grade::FAILED && fail.is_none();
    let judgments = Judgments {
        fantastic_count: Some(count(header.judgment_counts[0])),
        excellent_count: Some(count(header.judgment_counts[1])),
        great_count: Some(count(header.judgment_counts[2])),
        decent_count: Some(count(header.judgment_counts[3])),
        way_off_count: Some(count(header.judgment_counts[4])),
        miss_count: Some(count(header.judgment_counts[5])),
        held_hold_count: Some(count(header.holds_held)),
        hold_count: Some(count(header.holds_total)),
        held_roll_count: Some(count(header.rolls_held)),
        roll_count: Some(count(header.rolls_total)),
        avoided_mine_count: Some(count(header.mines_avoided)),
        mine_count: Some(count(header.mines_total)),
        hit_hand_count: Some(count(header.hands_achieved)),
        ..Judgments::default()
    };
    let played = match kind {
        Type::COURSE => Played::UnresolvedCourse(hash.to_owned()),
        _ => Played::UnresolvedChart(hash.to_owned()),
    };
    Ok(Score {
        r#type: Some(kind.into()),
        played: Some(played),
        score_percent: Some(percent),
        ex_score_percent: Some(header.ex_score_percent),
        hard_ex_score_percent: Some(header.hard_ex_score_percent),
        grade: Some(grade.into()),
        passed: Some(passed),
        fail_offset_seconds: fail,
        judgments: Some(judgments).into(),
        music_rate: Some(rate),
        play_time: Some(timestamp(played_at_ms)).into(),
        ..Score::default()
    })
}

/// Counts are not negative in the file, and the schema says so too.
fn count(value: u32) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

fn check_percent(name: &str, percent: f64) -> Result<(), String> {
    if percent.is_finite() && (0.0..=100.0).contains(&percent) {
        Ok(())
    } else {
        Err(format!("the {name} is {percent} percent"))
    }
}

fn timestamp(played_at_ms: i64) -> Timestamp {
    let seconds = played_at_ms.div_euclid(1000);
    let nanos = i32::try_from(played_at_ms.rem_euclid(1000) * 1_000_000).unwrap_or_default();
    Timestamp {
        seconds,
        nanos,
        ..Timestamp::default()
    }
}

fn grade(grade: deadsync_score::Grade) -> Grade {
    match grade {
        deadsync_score::Grade::Quint => Grade::QUINT,
        deadsync_score::Grade::Tier01 => Grade::TIER01,
        deadsync_score::Grade::Tier02 => Grade::TIER02,
        deadsync_score::Grade::Tier03 => Grade::TIER03,
        deadsync_score::Grade::Tier04 => Grade::TIER04,
        deadsync_score::Grade::Tier05 => Grade::TIER05,
        deadsync_score::Grade::Tier06 => Grade::TIER06,
        deadsync_score::Grade::Tier07 => Grade::TIER07,
        deadsync_score::Grade::Tier08 => Grade::TIER08,
        deadsync_score::Grade::Tier09 => Grade::TIER09,
        deadsync_score::Grade::Tier10 => Grade::TIER10,
        deadsync_score::Grade::Tier11 => Grade::TIER11,
        deadsync_score::Grade::Tier12 => Grade::TIER12,
        deadsync_score::Grade::Tier13 => Grade::TIER13,
        deadsync_score::Grade::Tier14 => Grade::TIER14,
        deadsync_score::Grade::Tier15 => Grade::TIER15,
        deadsync_score::Grade::Tier16 => Grade::TIER16,
        deadsync_score::Grade::Tier17 => Grade::TIER17,
        deadsync_score::Grade::Failed => Grade::FAILED,
    }
}
