//! Which songs are copies of each other (ADR-0020).

use std::collections::HashMap;

/// Puts songs that share a chart in one group, also if they share it only through another song.
///
/// It takes one pair of song and chart for each steps, without charts that have no notes. The group is the lowest number of
/// the songs in it. A song that is not in the result has no copies.
#[must_use]
pub fn groups(charts_of_songs: impl IntoIterator<Item = (i64, i64)>) -> HashMap<i64, i64> {
    let mut parents = HashMap::new();
    let mut first_songs = HashMap::new();
    for (song, chart) in charts_of_songs {
        parents.entry(song).or_insert(song);
        let other = *first_songs.entry(chart).or_insert(song);
        let (a, b) = (find(&mut parents, song), find(&mut parents, other));
        parents.insert(a.max(b), a.min(b));
    }
    let songs: Vec<i64> = parents.keys().copied().collect();
    songs
        .into_iter()
        .map(|song| (song, find(&mut parents, song)))
        .collect()
}

/// The first song of the group. It makes the way there shorter for the next time.
fn find(parents: &mut HashMap<i64, i64>, song: i64) -> i64 {
    let mut first = song;
    while parents[&first] != first {
        first = parents[&first];
    }
    let mut next = song;
    while next != first {
        next = parents.insert(next, first).unwrap_or(first);
    }
    first
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_of_copies_belong_together() {
        // 1 and 2 share chart 10, and 2 and 3 share chart 20.
        let groups = groups([(3, 20), (2, 20), (2, 10), (1, 10), (4, 30)]);
        assert_eq!(groups[&1], 1);
        assert_eq!(groups[&2], 1);
        assert_eq!(groups[&3], 1);
        assert_eq!(groups[&4], 4);
    }

    #[test]
    fn the_order_does_not_count() {
        let mut pairs = vec![
            (1, 1),
            (2, 1),
            (3, 2),
            (4, 2),
            (2, 3),
            (4, 3),
            (5, 9),
            (5, 9),
        ];
        let expected = groups(pairs.clone());
        for _ in 0..pairs.len() {
            pairs.rotate_left(1);
            assert_eq!(groups(pairs.clone()), expected);
        }
        assert_eq!(expected[&3], 1);
    }
}
