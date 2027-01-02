//! The files of a player of `ITGmania`, `StepMania` and Project `OutFox`, all made up. Their form is that of files which the games wrote.

use std::{
    fmt::Write,
    fs,
    path::{Path, PathBuf},
};

/// A play, with the time on the clock of the machine.
#[derive(Clone)]
pub struct Score {
    /// The attributes of `Song` or `Course`.
    pub entry: &'static str,
    /// Those of `Steps` or `Trail`.
    pub steps: &'static str,
    pub time: &'static str,
    pub grade: &'static str,
    /// Fantastic to Way Off, and Miss.
    pub judgments: [u32; 6],
    /// Held, and dropped.
    pub holds: [u32; 2],
    /// Held, in all holds that were held.
    pub rolls: u32,
    pub modifiers: &'static str,
}

impl Default for Score {
    fn default() -> Self {
        Self {
            entry: "Dir='Songs/Pack/Song/'",
            steps: "Difficulty='Hard' StepsType='dance-single'",
            time: "2026-12-30 01:00:00",
            grade: "Tier05",
            judgments: [100, 20, 5, 2, 1, 3],
            holds: [8, 2],
            rolls: 0,
            modifiers: "m700, Overhead",
        }
    }
}

impl Score {
    fn is_course(&self) -> bool {
        self.entry.starts_with("Path=")
    }

    fn high_score(&self, guid: &str) -> String {
        let Self {
            time,
            grade,
            judgments: [w1, w2, w3, w4, w5, miss],
            holds: [held, dropped],
            rolls,
            modifiers,
            ..
        } = self;
        format!(
            "<HighScore>\n<Name>ANN</Name>\n<Grade>{grade}</Grade>\n<Score>116</Score>\n<PercentDP>0.955000</PercentDP>
<SurviveSeconds>90.500000</SurviveSeconds>\n<Modifiers>{modifiers}</Modifiers>\n<DateTime>{time}</DateTime>\n<PlayerGuid>{guid}</PlayerGuid>
<TapNoteScores>\n<HitMine>1</HitMine>\n<AvoidMine>3</AvoidMine>\n<Miss>{miss}</Miss>\n<W5>{w5}</W5>\n<W4>{w4}</W4>
<W3>{w3}</W3>\n<W2>{w2}</W2>\n<W1>{w1}</W1>\n</TapNoteScores>
<HoldNoteScores>\n<LetGo>{dropped}</LetGo>\n<Held>{held}</Held>\n<MissedHold>0</MissedHold>\n</HoldNoteScores>
<RadarValues>\n<Holds>{}</Holds>\n<Rolls>{rolls}</Rolls>\n</RadarValues>\n<Disqualified>0</Disqualified>\n</HighScore>\n",
            held - rolls
        )
    }
}

/// Writes the folder of a player, and gives it. `hearts` are what `OutFox` has in `Stats.xml`.
pub fn write_profile(data: &Path, guid: &str, scores: &[Score], hearts: &[&str]) -> PathBuf {
    let folder = data.join("Save/LocalProfiles/00000000");
    fs::create_dir_all(&folder).unwrap();
    let ini = "[Editable]\nBirthYear=0\nDisplayName=Ann\nLastUsedHighScoreName=ANN\n\n";
    fs::write(folder.join("Editable.ini"), ini).unwrap();
    fs::write(folder.join("Stats.xml"), stats(guid, scores, hearts)).unwrap();
    folder
}

/// The text of a `Stats.xml`. It has a screenshot too, which is a copy of a score and not a play.
pub fn stats(guid: &str, scores: &[Score], hearts: &[&str]) -> String {
    let mut lists = [String::new(), String::new()];
    for score in scores {
        let is_course = score.is_course();
        let (entry, steps) = if is_course {
            ("Course", "Trail")
        } else {
            ("Song", "Steps")
        };
        writeln!(
            lists[usize::from(is_course)],
            "<{entry} {}>\n<{steps} {}>\n<HighScoreList>\n<NumTimesPlayed>4</NumTimesPlayed>\n{}</HighScoreList>\n</{steps}>\n</{entry}>",
            score.entry,
            score.steps,
            score.high_score(guid),
        )
        .unwrap();
    }
    let [songs, courses] = lists;
    // `OutFox` names them so, which is no valid XML.
    let hearts = hearts.iter().enumerate();
    let hearts = hearts.map(|(place, song)| format!("<{place}>{song}</{place}>\n"));
    let hearts = hearts.collect::<String>();
    let screenshot = Score {
        time: "2026-12-31 23:00:00",
        ..Score::default()
    };
    let screenshot = screenshot.high_score(guid);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" ?>\n\n<Stats>\n<GeneralData>\n<DisplayName>Ann</DisplayName>\n<Guid>{guid}</Guid>
<FavSongs>\n{hearts}</FavSongs>\n</GeneralData>\n<SongScores>\n{songs}</SongScores>\n<CourseScores>\n{courses}</CourseScores>
<ScreenshotData>\n<Screenshot>\n{screenshot}</Screenshot>\n</ScreenshotData>\n</Stats>\n"
    )
}

/// Writes the file that some of the games make for each play.
pub fn write_upload(data: &Path, number: u32, guid: &str, score: &Score) -> PathBuf {
    let folder = data.join("Save/Upload");
    fs::create_dir_all(&folder).unwrap();
    let file = folder.join(format!("2026-12-30 {number:05}.xml"));
    let text = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" ?>\n\n<Stats>\n<MachineGuid>00000000000000ff</MachineGuid>\n<RecentSongScores>
<HighScoreForASongAndSteps>\n<Song {}/>\n<Steps {}/>\n{}</HighScoreForASongAndSteps>\n</RecentSongScores>\n</Stats>\n",
        score.entry,
        score.steps,
        score.high_score(guid)
    );
    fs::write(&file, text).unwrap();
    file
}
