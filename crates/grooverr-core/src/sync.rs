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

#[cfg(test)]
mod tests {
    use super::*;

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
}
