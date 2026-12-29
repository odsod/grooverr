//! Course files, as DeadSync finds their images.

use std::path::{Path, PathBuf};

/// Finds the banner of a course file, as DeadSync does.
#[must_use]
pub fn banner(course_file: &Path, tag: &str) -> Option<PathBuf> {
    rssp::course::resolve_course_banner_path(course_file, tag)
}

#[cfg(test)]
mod tests {
    use rssp::course::{CourseSong, StepsSpec};

    use grooverr_core::course;

    const FILE: &str = "#COURSE:One;\n#COURSE:Two;\n#METER:Medium;\n#METER:Hard:8;\n\
        #SONG:Pack\\One:Regular:1.5x;\n#SONG:Missing:8..10:;\n\
        #SONGSELECT:GROUP=Pack:TITLE=thank u\\, next:METER=7-9:SORT=FewestPlays,2:MODS=2x:GAINLIVES=2:GAINSECONDS=15;\n\
        // #SONG:Pack\\Behind:Hard:;\n";

    #[test]
    fn the_reader_matches_rssp() {
        let theirs = rssp::course::parse_crs(FILE.as_bytes()).unwrap();
        let ours = course::parse(FILE.as_bytes()).unwrap().course;
        assert_eq!(ours.display_name.as_deref(), Some("Two"));
        assert_eq!(ours.entries.len(), theirs.entries.len());
        let levels: Vec<_> = ours
            .levels
            .iter()
            .map(|level| (level.difficulty.unwrap().to_i32(), level.level.unwrap()))
            .collect();
        let expected: Vec<_> = theirs
            .meters
            .iter()
            .enumerate()
            .filter_map(|(difficulty, meter)| {
                meter.map(|meter| (i32::try_from(difficulty).unwrap() + 1, meter))
            })
            .collect();
        assert_eq!(levels, expected);
        assert_eq!(ours.life_count, (theirs.lives > 0).then_some(theirs.lives));
        for (our, their) in ours.entries.iter().zip(&theirs.entries) {
            let pick = our.pick.clone().unwrap();
            match &their.song {
                CourseSong::Fixed { group, song } => {
                    let text = match pick {
                        grooverr_proto::v1::course::entry::Pick::UnresolvedSong(text) => text,
                        other => panic!("{other:?} is not unresolved song"),
                    };
                    assert_eq!(
                        course::song_folders(&text),
                        Some((group.clone(), song.clone()))
                    );
                }
                _ => {
                    assert!(
                        matches!(pick, grooverr_proto::v1::course::entry::Pick::Rule(_)),
                        "{pick:?} is not a rule"
                    );
                }
            }
            match (&their.steps, our.difficulty) {
                (StepsSpec::Difficulty(_), Some(_)) | (StepsSpec::Unknown { .. }, None) => {}
                (StepsSpec::MeterRange { low, high }, _) => {
                    assert_eq!((our.min_level, our.max_level), (Some(*low), Some(*high)));
                }
                (steps, difficulty) => panic!("{steps:?} and {difficulty:?} differ"),
            }
        }
        let select = &ours.entries[2];
        assert_eq!(
            select.pick,
            Some(grooverr_proto::v1::course::entry::Pick::Rule(
                "GROUP=Pack:TITLE=thank u\\, next:METER=7-9:SORT=FewestPlays,2".to_owned()
            ))
        );
        assert_eq!(select.modifiers.as_deref(), Some("2x"));
        assert_eq!(select.gain_life_count, Some(2));
        assert_eq!(select.gain_seconds, Some(15));
        let behind = &ours.entries[3];
        assert_eq!(
            behind.pick,
            Some(grooverr_proto::v1::course::entry::Pick::UnresolvedSong(
                "Pack\\Behind".to_owned()
            ))
        );
    }
}
