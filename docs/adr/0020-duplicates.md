# ADR-0020: Duplicates

## Status

Proposed

## Date

2026-12-28

## Context

- The same song is often published in several packs. In a test library, 9% of the songs
  share a chart with a song in another pack
  ([research](../research/chart-hash.md#duplicates-in-a-real-library)).
- A player thinks of them as one song: a heart or a score on one should count for all.
- DeadSync stores hearts and scores by chart, so it shares them already, but only where the
  charts are the same ([research](../research/deadsync-profiles.md#songs-that-share-a-chart)).

## Decision

**Keep and show every copy. Share what a player does with it.**

### What is a duplicate

| Two songs are      | When                                       | Grooverr                                |
| ------------------ | ------------------------------------------ | --------------------------------------- |
| **Copies**         | They share at least one chart              | One song for a player                   |
| **Other versions** | Same title and artist, but no shared chart | Two songs. A search by title finds both |

- Copies are found by chart hash, never by name. A chart without steps does not count, because all of them have the same hash.
- Copies of copies belong together: if A shares a chart with B, and B with C, all three are
  copies.

### What copies share

- **Hearts:** a song has a heart if any chart of it or of its copies has one. To set
  one is to set it on all charts of all copies, so that each copy shows it in the game too. To
  remove it is to clear the same charts. Each is a batch call ([ADR-0022](0022-api-schema.md#one-or-many)).
- **Scores** belong to the chart, and show on every copy that has it.

### What stays separate

- **Files:** every copy stays in `packs/`, as published.
- **The game** shows each copy in its own pack, so packs stay whole.
- **Playlists** name one copy, the one that the user chose.
- **Sync** is decided for each copy, because it can differ
  ([ADR-0010](0010-sync-correction.md)).

### What a user sees in grooverr

- Lists show copies as one song, with its packs. A user can open it to see what differs:
  charts, sync, audio and pack.
- Nothing is removed because it is a copy. A user can remove one from a projection, as any song.

## Alternatives considered

### Show only one copy in the game

- Shorter lists, but packs would have holes, and grooverr would have to choose a copy, swap
  copies and correct playlists.

### Copies only if all charts are the same

- It misses 40% of the pairs in the test library. Mostly, one copy only has a chart more.

### Compare title and artist

- Most songs with the same title and artist have other steps. They are not duplicates.

## Consequences

- A song with three copies shows three times in the game's list of favorites.
- A heart that is set in the game covers one chart. A copy without that chart shows the
  heart in grooverr, but not in the game.
- The groups can change when a pack is added or removed.
