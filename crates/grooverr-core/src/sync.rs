//! Which sync a song has (ADR-0010).

use grooverr_proto::v1::{Sync, song::SyncReason};

/// What is said about the sync of a song. Each is a known one, or nothing.
#[derive(Debug, Clone, Copy, Default)]
pub struct Statements {
    /// A user chose it for the song.
    pub song_choice: Option<Sync>,
    /// A user chose it for the pack.
    pub pack_choice: Option<Sync>,
    /// `Pack.ini` says it.
    pub published: Option<Sync>,
    /// The site that it came from says it.
    pub indexer: Option<Sync>,
}

/// The change to add to every `#OFFSET` to move a song from `song` sync to `projection` sync.
///
/// `None` if the two are the same, or one is not known.
#[must_use]
pub fn correction_delta(song: Sync, projection: Sync) -> Option<f32> {
    const BIAS_SECONDS: f32 = 0.009;
    match (song, projection) {
        (Sync::NULL_SYNC, Sync::ITG_SYNC) => Some(BIAS_SECONDS),
        (Sync::ITG_SYNC, Sync::NULL_SYNC) => Some(-BIAS_SECONDS),
        _ => None,
    }
}

/// The sync that counts, and why. The first statement wins, and we never guess.
#[must_use]
pub fn effective(said: Statements) -> (Sync, SyncReason) {
    let by_user = said.song_choice.or(said.pack_choice);
    [
        (by_user, SyncReason::USER),
        (said.published, SyncReason::PACK),
        (said.indexer, SyncReason::INDEXER),
    ]
    .into_iter()
    .find_map(|(sync, reason)| Some((sync?, reason)))
    .unwrap_or((Sync::SYNC_UNKNOWN, SyncReason::SYNC_REASON_UNKNOWN))
}

/// ITG packs are made for a game that plays this much too late.
const ITG_OFFSET_SECONDS: f32 = 0.009;

/// How far the offsets of a song move, so that it has the sync `wanted`. Nothing if it has that already, or if nobody knows
/// what it has.
#[must_use]
pub fn correction_delta(song: Sync, wanted: Sync) -> Option<f32> {
    match (song, wanted) {
        (Sync::ITG_SYNC, Sync::NULL_SYNC) => Some(-ITG_OFFSET_SECONDS),
        (Sync::NULL_SYNC, Sync::ITG_SYNC) => Some(ITG_OFFSET_SECONDS),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_other_known_sync_is_corrected() {
        let (null, itg, unknown) = (Sync::NULL_SYNC, Sync::ITG_SYNC, Sync::SYNC_UNKNOWN);
        assert_eq!(correction_delta(itg, null), Some(-0.009));
        assert_eq!(correction_delta(null, itg), Some(0.009));
        for (song, wanted) in [(null, null), (itg, itg), (unknown, null), (unknown, itg)] {
            assert_eq!(correction_delta(song, wanted), None);
        }
    }

    #[test]
    fn the_first_statement_wins() {
        let all = Statements {
            song_choice: Some(Sync::NULL_SYNC),
            pack_choice: Some(Sync::ITG_SYNC),
            published: Some(Sync::ITG_SYNC),
            indexer: Some(Sync::ITG_SYNC),
        };
        assert_eq!(effective(all), (Sync::NULL_SYNC, SyncReason::USER));

        let no_song = Statements {
            song_choice: None,
            ..all
        };
        assert_eq!(effective(no_song), (Sync::ITG_SYNC, SyncReason::USER));

        let no_user = Statements {
            pack_choice: None,
            ..no_song
        };
        assert_eq!(effective(no_user), (Sync::ITG_SYNC, SyncReason::PACK));

        let only_site = Statements {
            published: None,
            ..no_user
        };
        assert_eq!(effective(only_site), (Sync::ITG_SYNC, SyncReason::INDEXER));
    }

    #[test]
    fn not_stated_is_not_itg() {
        assert_eq!(
            effective(Statements::default()),
            (Sync::SYNC_UNKNOWN, SyncReason::SYNC_REASON_UNKNOWN)
        );
    }

    #[test]
    fn a_sync_correction_is_one_bias() {
        assert_eq!(
            correction_delta(Sync::NULL_SYNC, Sync::ITG_SYNC),
            Some(0.009)
        );
        assert_eq!(
            correction_delta(Sync::ITG_SYNC, Sync::NULL_SYNC),
            Some(-0.009)
        );
        for (song, projection) in [
            (Sync::NULL_SYNC, Sync::NULL_SYNC),
            (Sync::ITG_SYNC, Sync::ITG_SYNC),
            (Sync::SYNC_UNKNOWN, Sync::NULL_SYNC),
            (Sync::NULL_SYNC, Sync::SYNC_UNKNOWN),
        ] {
            assert_eq!(correction_delta(song, projection), None);
        }
    }
}
