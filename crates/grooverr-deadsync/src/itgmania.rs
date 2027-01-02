//! Reads the profiles of `ITGmania`, `StepMania` and Project `OutFox`, which write the same files, as the import of `DeadSync` does.
//!
//! The folder of a player also has files with login keys. Nothing here opens them, so `read_profile_dir` of the import is not used.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use deadlib_compress::gzip;
use deadsync_import::{
    itg::{parse_favorites_text, read_source_guid},
    xml::{self, XmlNode},
};
use deadsync_profile::{FAVORITES_FILE, profile_guid_from_itgmania_guid};
use deadsync_score::{ImportedHighScore, local_score_from_itg};
use grooverr_core::steps_type;
use grooverr_proto::v1::{
    Play, StepsType,
    play::{Judgments, Type},
};
use jiff::civil::DateTime;

use crate::{profile::Profile, score::play};

/// The file with the name of the player.
pub const PROFILE_FILE: &str = "Editable.ini";

/// Scores and hearts from a file, as the game saved them.
#[derive(Debug, Clone, Default)]
pub struct Stats {
    /// The scores.
    pub scores: Vec<Score>,
    /// The folders of the songs with a heart, such as `/Songs/Pack/Song/`. Only `OutFox` has them here.
    pub hearts: Vec<String>,
    /// What is wrong with the first score that does not fit, if there is one. The others are read.
    pub wrong: Option<String>,
}

/// One play.
#[derive(Debug, Clone)]
pub struct Score {
    /// The `Guid` of the profile, if the file says it.
    pub guid: Option<String>,
    /// What was played.
    pub played: Played,
    /// When, on the clock of the machine.
    pub time: DateTime,
    /// The result, without what was played and when.
    pub play: Play,
}

/// What was played, by the names that the game has for it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Played {
    /// Steps of a song.
    Chart {
        /// The folder of the song, such as `Songs/Pack/Song/`.
        song: String,
        /// Such as `dance-single`.
        steps_type: String,
        /// Such as `Hard`.
        difficulty: String,
        /// The name of an edit. Empty for other steps.
        description: String,
    },
    /// The path of the course in the data folder, such as `Courses/Mine/Weekend.crs`.
    Course(String),
}

impl Played {
    /// All of it in one line, such as `Songs/Pack/Song/ dance-single Hard`.
    #[must_use]
    pub fn text(&self) -> String {
        match self {
            Self::Chart {
                song,
                steps_type,
                difficulty,
                description,
            } => format!("{song} {steps_type} {difficulty} {description}")
                .trim_end()
                .to_owned(),
            Self::Course(path) => path.clone(),
        }
    }

    /// The type of the steps. Not known for a course.
    #[must_use]
    pub fn steps_type(&self) -> StepsType {
        match self {
            Self::Chart { steps_type, .. } => steps_type::from_simfile(steps_type),
            Self::Course(_) => StepsType::STEPS_TYPE_UNKNOWN,
        }
    }

    fn kind(&self) -> Type {
        match self {
            Self::Chart { .. } => Type::CHART,
            Self::Course(_) => Type::COURSE,
        }
    }
}

/// The profile in a folder. Nothing if the folder is not one of a player, or the player has no `Guid`: the first play gives it.
///
/// # Errors
///
/// If a file is there and cannot be read.
pub fn read_profile(folder: &Path) -> io::Result<Option<Profile>> {
    let Some(ini) = read_if_there(&folder.join(PROFILE_FILE))? else {
        return Ok(None);
    };
    let Some(stats) = stats_file(folder)? else {
        return Ok(None);
    };
    // The function of the import does not say that it cannot read the file.
    fs::File::open(stats)?;
    let guid = read_source_guid(folder);
    let Some(guid) = guid.and_then(|guid| profile_guid_from_itgmania_guid(&guid)) else {
        return Ok(None);
    };
    let ini = String::from_utf8_lossy(&ini);
    Ok(Some(Profile {
        name: value(&ini, "DisplayName").unwrap_or_else(|| guid.clone()),
        initials: value(&ini, "LastUsedHighScoreName"),
        guid,
    }))
}

/// The file with the scores of a profile, which can be compressed.
///
/// # Errors
///
/// If nobody can say if it is there.
pub fn stats_file(folder: &Path) -> io::Result<Option<PathBuf>> {
    for name in ["Stats.xml", "Stats.xml.gz"] {
        let file = folder.join(name);
        if file.try_exists()? {
            return Ok(Some(file));
        }
    }
    Ok(None)
}

/// The songs with a heart of the theme Simply Love, such as `Pack/Song`. None without that theme.
///
/// # Errors
///
/// If the file is there and cannot be read.
pub fn read_hearts(folder: &Path) -> io::Result<Vec<String>> {
    let bytes = read_if_there(&folder.join(FAVORITES_FILE))?.unwrap_or_default();
    Ok(parse_favorites_text(&String::from_utf8_lossy(&bytes)))
}

/// Reads the scores of a profile, or the file that some of the games write for each play.
///
/// # Errors
///
/// If the file cannot be read, or is not one of them.
pub fn read_stats(file: &Path) -> io::Result<Stats> {
    let mut bytes = fs::read(file)?;
    if file.extension().is_some_and(|extension| extension == "gz") {
        bytes = gzip::read_prefix(&bytes, usize::MAX)?;
    }
    parse(&String::from_utf8_lossy(&bytes))
}

fn parse(text: &str) -> io::Result<Stats> {
    let invalid = |what: String| io::Error::new(io::ErrorKind::InvalidData, what);
    let root = xml::parse(text).map_err(|error| invalid(error.to_string()))?;
    if root.tag != "Stats" {
        return Err(invalid(format!("it has `{}` and not `Stats`", root.tag)));
    }
    let hearts = root.child("GeneralData");
    let hearts = hearts.and_then(|general| general.child("FavSongs"));
    let hearts = hearts.into_iter().flat_map(|all| all.children.iter());
    let mut stats = Stats {
        hearts: hearts.map(|heart| heart.text.trim().to_owned()).collect(),
        ..Stats::default()
    };
    // Not the scores of the screenshots, which are copies.
    for (list, entry, steps) in [
        ("SongScores", "Song", "Steps"),
        ("CourseScores", "Course", "Trail"),
    ] {
        let list = root.child(list).into_iter();
        for entry in list.flat_map(|list| list.children_named(entry)) {
            for steps in entry.children_named(steps) {
                let scores = steps.child("HighScoreList").into_iter();
                for score in scores.flat_map(|scores| scores.children_named("HighScore")) {
                    stats.add(entry, steps, score);
                }
            }
        }
    }
    for (list, each, entry, steps) in [
        (
            "RecentSongScores",
            "HighScoreForASongAndSteps",
            "Song",
            "Steps",
        ),
        (
            "RecentCourseScores",
            "HighScoreForACourseAndTrail",
            "Course",
            "Trail",
        ),
    ] {
        let list = root.child(list).into_iter();
        for each in list.flat_map(|list| list.children_named(each)) {
            let parts = (
                each.child(entry),
                each.child(steps),
                each.child("HighScore"),
            );
            if let (Some(entry), Some(steps), Some(score)) = parts {
                stats.add(entry, steps, score);
            }
        }
    }
    Ok(stats)
}

impl Stats {
    fn add(&mut self, entry: &XmlNode<'_>, steps: &XmlNode<'_>, score: &XmlNode<'_>) {
        match read_score(entry, steps, score) {
            Ok(score) => self.scores.push(score),
            Err(what) => _ = self.wrong.get_or_insert(what),
        }
    }
}

fn read_score(
    entry: &XmlNode<'_>,
    steps: &XmlNode<'_>,
    score: &XmlNode<'_>,
) -> Result<Score, String> {
    let played = played(entry, steps)?;
    let what = |what: &str| format!("a score of `{}` has {what}", played.text());
    let time = score.child_text("DateTime");
    let time = time
        .parse::<DateTime>()
        .map_err(|_error| what(&format!("the time `{time}`")))?;
    let high_score = high_score(score);
    let entry = local_score_from_itg(&high_score)
        .ok_or_else(|| what(&format!("the grade `{}`", high_score.grade)))?;
    let header = entry.header();
    let mut play = play(&played.text(), played.kind(), 0, &header).map_err(|wrong| what(&wrong))?;
    play.play_time = None.into();
    // The file has neither. The import knows only that a perfect score has all of it.
    play.ex_score_percent = play.ex_score_percent.filter(|percent| *percent > 0.0);
    play.hard_ex_score_percent = None;
    if let Some(judgments) = play.judgments.as_option_mut() {
        judgments.hit_hand_count = None;
        // Holds and rolls are one number in the file. Only without rolls is it that of the holds.
        let rolls = score.child("RadarValues");
        let rolls = rolls.and_then(|radar| radar.child_parse::<f64>("Rolls"));
        let (holds, held) = match rolls {
            Some(0.0) => (judgments.hold_count, judgments.held_hold_count),
            _ => (None, None),
        };
        *judgments = Judgments {
            hold_count: holds,
            held_hold_count: held,
            roll_count: None,
            held_roll_count: None,
            ..std::mem::take(judgments)
        };
    }
    let guid = score.child_text("PlayerGuid");
    Ok(Score {
        guid: profile_guid_from_itgmania_guid(guid),
        played,
        time,
        play,
    })
}

fn played(entry: &XmlNode<'_>, steps: &XmlNode<'_>) -> Result<Played, String> {
    let get = |node: &XmlNode<'_>, name: &str| node.attr(name).unwrap_or_default().to_owned();
    let (path, song) = (get(entry, "Path"), get(entry, "Dir"));
    if !path.is_empty() {
        return Ok(Played::Course(path));
    }
    let (steps_type, difficulty) = (get(steps, "StepsType"), get(steps, "Difficulty"));
    if song.is_empty() || steps_type.is_empty() || difficulty.is_empty() {
        return Err("a score does not say what was played".to_owned());
    }
    // `OutFox` has `StepsType_Dance_Single`.
    let steps_type = match steps_type.strip_prefix("StepsType_") {
        Some(name) => name.to_ascii_lowercase().replace('_', "-"),
        None => steps_type,
    };
    Ok(Played::Chart {
        song,
        steps_type,
        difficulty,
        description: get(steps, "Description"),
    })
}

fn high_score(score: &XmlNode<'_>) -> ImportedHighScore {
    let count = |list: &str, name: &str| {
        let list = score.child(list);
        list.and_then(|list| list.child_parse(name))
            .unwrap_or_default()
    };
    let taps = |name| count("TapNoteScores", name);
    let holds = |name| count("HoldNoteScores", name);
    ImportedHighScore {
        grade: score.child_text("Grade").to_owned(),
        percent_dp: score.child_parse("PercentDP").unwrap_or_default(),
        score: score.child_parse("Score"),
        date_time: String::new(),
        w1: taps("W1"),
        w2: taps("W2"),
        w3: taps("W3"),
        w4: taps("W4"),
        w5: taps("W5"),
        miss: taps("Miss"),
        hit_mine: taps("HitMine"),
        avoid_mine: taps("AvoidMine"),
        held: holds("Held"),
        let_go: holds("LetGo"),
        missed_hold: holds("MissedHold"),
        survive_seconds: score.child_parse("SurviveSeconds").unwrap_or_default(),
        modifiers: score.child_text("Modifiers").to_owned(),
    }
}

fn read_if_there(file: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::read(file) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        read => read.map(Some),
    }
}

/// A value of `Editable.ini`, which has one section. Nothing if it is empty.
fn value(ini: &str, key: &str) -> Option<String> {
    let mut lines = ini.lines().filter_map(|line| line.split_once('='));
    let (_, value) = lines.find(|(name, _)| name.trim().eq_ignore_ascii_case(key))?;
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_owned())
}
