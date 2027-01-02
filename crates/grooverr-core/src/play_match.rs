//! Which records are of one dance: the files of the game, the plays on sites, and what a user deleted (ADR-0048).

use grooverr_proto::v1::play::Judgments;

/// How long after the dance a site can receive it. Also how far apart two sites can receive it.
const LATEST_MS: i64 = 10 * 60 * 1000;

/// How long before the dance a site can receive it, because two clocks differ.
const EARLIEST_MS: i64 = -2 * 60 * 1000;

/// Who made a record. A dance has at most one of each.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    /// The path of a game that has a file of it.
    Game(String),
    /// The path of the site.
    Site(String),
    /// A user deleted the play. Its times are those that the play had.
    Deletion,
}

/// What one source says of a dance. All records here are of one player on one chart.
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    /// Who made it.
    pub source: Source,
    /// Tells two records of one source apart.
    pub id: String,
    /// When it was danced, in milliseconds.
    pub play_ms: Option<i64>,
    /// When a site received it, in milliseconds.
    pub receive_ms: Option<i64>,
    /// The speed of the music.
    pub music_rate: Option<f64>,
    /// One without judgments fits nothing.
    pub judgments: Option<Judgments>,
}

impl Record {
    fn time(&self) -> i64 {
        self.play_ms.or(self.receive_ms).unwrap_or_default()
    }
}

/// Puts the records of each dance together, as indexes into `records`. The order of `records` makes no difference to which are together.
///
/// The closest times go together first, and then the older ones. Two groups become one if all their records still fit.
#[must_use]
pub fn dances(records: &[Record]) -> Vec<Vec<usize>> {
    let mut order = (0..records.len()).collect::<Vec<_>>();
    order.sort_by_key(|&index| {
        let record = &records[index];
        (record.time(), &record.source, &record.id)
    });
    let mut pairs = Vec::new();
    for (place, &first) in order.iter().enumerate() {
        for &second in &order[place + 1..] {
            if let Some(apart) = apart(&records[first], &records[second]) {
                pairs.push((apart, first, second));
            }
        }
    }
    // Stable, so those that are equally far apart stay in the order of their time.
    pairs.sort_by_key(|(apart, ..)| *apart);
    let mut groups = order.iter().map(|&index| vec![index]).collect::<Vec<_>>();
    for (_, first, second) in pairs {
        let place = |index| groups.iter().position(|group| group.contains(&index));
        let (Some(one), Some(other)) = (place(first), place(second)) else {
            continue;
        };
        let fits = |&a: &usize| {
            let fits = |&b: &usize| apart(&records[a], &records[b]).is_some();
            groups[other].iter().all(fits)
        };
        if one != other && groups[one].iter().all(fits) {
            let moved = std::mem::take(&mut groups[other]);
            groups[one].extend(moved);
        }
    }
    groups.retain(|group| !group.is_empty());
    groups
}

/// How far apart the times of two records are in milliseconds, if they can be of one dance.
fn apart(one: &Record, other: &Record) -> Option<i64> {
    let same = one.source != other.source
        && agree(hundredths(one.music_rate), hundredths(other.music_rate))
        && same_judgments(one.judgments.as_ref()?, other.judgments.as_ref()?);
    if !same {
        return None;
    }
    // Two that know when it was danced must say the same: a deletion and the file that it was for.
    if let (Some(one), Some(other)) = (one.play_ms, other.play_ms) {
        return (one == other).then_some(0);
    }
    if let (Some(one), Some(other)) = (one.receive_ms, other.receive_ms) {
        let apart = (one - other).abs();
        return (apart <= LATEST_MS).then_some(apart);
    }
    let (play, receive) = match (one.play_ms, other.receive_ms) {
        (Some(play), Some(receive)) => (play, receive),
        _ => (other.play_ms?, one.receive_ms?),
    };
    let late = receive - play;
    (EARLIEST_MS..=LATEST_MS)
        .contains(&late)
        .then_some(late.abs())
}

/// Each side rounds in its own way.
#[expect(clippy::cast_possible_truncation, reason = "a rate is a small number")]
fn hundredths(rate: Option<f64>) -> Option<i64> {
    rate.map(|rate| (rate * 100.0).round() as i64)
}

/// What one side does not say is no difference.
fn agree<T: PartialEq + Copy>(one: Option<T>, other: Option<T>) -> bool {
    one.is_none() || other.is_none() || one == other
}

/// Hands do not count, because no site has them.
fn same_judgments(one: &Judgments, other: &Judgments) -> bool {
    let counts = |judgments: &Judgments| {
        [
            judgments.fantastic_count,
            judgments.excellent_count,
            judgments.great_count,
            judgments.decent_count,
            judgments.way_off_count,
            judgments.miss_count,
            judgments.held_hold_count,
            judgments.hold_count,
            judgments.held_roll_count,
            judgments.roll_count,
            judgments.avoided_mine_count,
            judgments.mine_count,
        ]
    };
    let mut pairs = counts(one).into_iter().zip(counts(other));
    pairs.all(|(one, other)| agree(one, other))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    const SECOND: i64 = 1000;
    const MINUTE: i64 = 60 * SECOND;

    fn record(source: Source, id: &str) -> Record {
        Record {
            source,
            id: id.to_owned(),
            play_ms: None,
            receive_ms: None,
            music_rate: Some(1.0),
            judgments: Some(Judgments {
                fantastic_count: Some(100),
                miss_count: Some(3),
                ..Judgments::default()
            }),
        }
    }

    fn file(id: &str, play_ms: i64) -> Record {
        Record {
            play_ms: Some(play_ms),
            ..record(Source::Game("games/one".to_owned()), id)
        }
    }

    fn on(site: &str, id: &str, receive_ms: i64) -> Record {
        Record {
            receive_ms: Some(receive_ms),
            ..record(Source::Site(site.to_owned()), id)
        }
    }

    fn deleted(id: &str, play_ms: Option<i64>, receive_ms: Option<i64>) -> Record {
        Record {
            play_ms,
            receive_ms,
            ..record(Source::Deletion, id)
        }
    }

    /// The IDs that are together, such as `a+x`.
    fn together(records: &[Record]) -> BTreeSet<String> {
        let name = |group: &Vec<usize>| {
            let mut ids = group
                .iter()
                .map(|&index| records[index].id.as_str())
                .collect::<Vec<_>>();
            ids.sort_unstable();
            ids.join("+")
        };
        dances(records).iter().map(name).collect()
    }

    fn check(records: &[Record], expected: &[&str]) {
        let expected = expected.iter().map(|&group| group.to_owned()).collect();
        assert_eq!(together(records), expected, "{records:#?}");
    }

    #[test]
    fn a_file_and_a_site_within_the_limit() {
        let play = 100 * MINUTE;
        for (receive, fits) in [
            (play, true),
            (play + 10 * MINUTE, true),
            (play + 10 * MINUTE + 1, false),
            (play - 2 * MINUTE, true),
            (play - 2 * MINUTE - 1, false),
        ] {
            let expected = if fits { &["a+x"][..] } else { &["a", "x"] };
            check(&[file("a", play), on("s", "x", receive)], expected);
        }
    }

    #[test]
    fn another_rate_or_judgment_is_another_dance() {
        let site = on("s", "x", SECOND);
        let fast = Record {
            music_rate: Some(1.1),
            ..site.clone()
        };
        check(&[file("a", 0), fast], &["a", "x"]);
        let old = Record {
            music_rate: None,
            ..site.clone()
        };
        check(&[file("a", 0), old], &["a+x"]);
        let rounded = Record {
            music_rate: Some(1.000_000_02),
            ..site.clone()
        };
        check(&[file("a", 0), rounded], &["a+x"]);
        let mut better = site.clone();
        better.judgments.as_mut().unwrap().miss_count = Some(2);
        check(&[file("a", 0), better], &["a", "x"]);
        let bare = Record {
            judgments: None,
            ..site.clone()
        };
        check(&[file("a", 0), bare], &["a", "x"]);
        let mut hands = file("a", 0);
        hands.judgments.as_mut().unwrap().hit_hand_count = Some(4);
        check(&[hands, site], &["a+x"]);
    }

    #[test]
    fn two_equal_plays_in_a_row_stay_two() {
        let (a, b) = (file("a", 0), file("b", 3 * MINUTE));
        let (x, y) = (on("s", "x", 5 * SECOND), on("s", "y", 3 * MINUTE + SECOND));
        check(
            &[a.clone(), b.clone(), x.clone(), y.clone()],
            &["a+x", "b+y"],
        );
        // One is missing on a side, and the closest wins.
        check(&[a.clone(), b.clone(), y.clone()], &["a", "b+y"]);
        check(&[a, x, y], &["a+x", "y"]);
    }

    #[test]
    fn the_older_goes_first_if_equally_close() {
        let (a, b) = (file("a", 0), file("b", 2 * MINUTE));
        check(&[b, a, on("s", "x", MINUTE)], &["a+x", "b"]);
    }

    #[test]
    fn three_sources_are_one_dance_only_if_all_fit() {
        let (a, x) = (file("a", 0), on("s", "x", 9 * MINUTE));
        check(
            &[a.clone(), x.clone(), on("t", "y", 10 * MINUTE)],
            &["a+x+y"],
        );
        // It fits the other site, and not the file.
        check(&[a, x, on("t", "y", 11 * MINUTE)], &["a", "x+y"]);
    }

    #[test]
    fn a_deletion_takes_one_of_each_source() {
        let gone = deleted("d", Some(0), None);
        // The copy of the site comes later than the deletion.
        check(&[gone.clone(), on("s", "x", 5 * SECOND)], &["d+x"]);
        // The file comes back, and another equal play stays.
        check(
            &[gone.clone(), file("a", 0), file("b", MINUTE)],
            &["a+d", "b"],
        );
        check(
            &[
                gone,
                file("b", 3 * MINUTE),
                on("s", "x", 5 * SECOND),
                on("s", "y", 3 * MINUTE + SECOND),
            ],
            &["d+x", "b+y"],
        );
        // A play that only a site had, and then its file comes.
        check(
            &[
                deleted("d", None, Some(5 * SECOND)),
                on("s", "x", 5 * SECOND),
                file("a", 0),
            ],
            &["a+d+x"],
        );
        // A play with both times.
        check(
            &[
                deleted("d", Some(0), Some(5 * SECOND)),
                on("s", "x", 5 * SECOND),
                on("s", "y", 15 * SECOND),
            ],
            &["d+x", "y"],
        );
    }

    #[test]
    fn any_records_in_any_order() {
        let mut random = fastrand::Rng::with_seed(7);
        for _ in 0..2000 {
            let mut records = Vec::new();
            for id in 0..random.usize(0..9) {
                let (id, time) = (id.to_string(), random.i64(0..30) * MINUTE);
                records.push(match random.u8(0..5) {
                    0 | 1 => file(&id, time),
                    2 => on("s", &id, time),
                    3 => on("t", &id, time),
                    _ => {
                        let receive = random.bool().then(|| time + random.i64(0..10) * MINUTE);
                        deleted(&id, Some(time), receive)
                    }
                });
            }
            let found = together(&records);
            for group in dances(&records) {
                for (place, &one) in group.iter().enumerate() {
                    for &other in &group[place + 1..] {
                        assert!(apart(&records[one], &records[other]).is_some());
                    }
                }
            }
            let mut ids = found
                .iter()
                .flat_map(|group| group.split('+'))
                .collect::<Vec<_>>();
            ids.sort_unstable();
            let all = records.iter().map(|record| record.id.as_str());
            assert_eq!(ids, all.collect::<Vec<_>>(), "each is in one group");
            random.shuffle(&mut records);
            assert_eq!(together(&records), found, "the order makes no difference");
        }
    }
}
