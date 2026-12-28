# ADR-0010: One sync convention in a projection

## Status

Proposed

## Date

2026-12-28

## Context

- Simfiles follow two sync conventions, 9 ms apart: NULL and ITG
  ([research](../research/9ms-sync.md)).
- `Pack.ini` can name the convention, but only for a whole pack. Many packs are
  mixed.
- With default settings, DeadSync ignores that value, and ITGmania does not.
- A change of `#OFFSET` does not change the chart hash.

## Decision

**A projection has one sync, or leaves all songs as published. Originals never change.**

- The sync is a setting of the projection: `NULL`, `ITG` or none. It says what the game expects.
- In the API they are `NULL_SYNC` and `ITG_SYNC`. `NULL` alone would look like `null`, which means "not set" in JSON and
  in a filter. "Default" is a third thing in the games: what the setting of the game says.
- **NULL is what we advise**: it is the true value. ITG is for a game that is tuned to ITG packs already.
  None is for a first try, and changes nothing.

- For a song with ITG sync in a NULL projection, the projection gets a new simfile with 9 ms taken off every
  `#OFFSET`, also those of single charts. In an ITG projection, a NULL song gets 9 ms more. Audio and images stay hardlinks.
- `Pack.ini` in the projection says the sync of the projection in `SyncOffset`. The song then plays the
  same in both games, whatever their sync settings.
- **All `.ssc` and `.sm` files of the folder are corrected,** because another game can read another one of them.
- **Only this one correction.** Grooverr moves it by exactly 9 ms, or not at all. It never
  tunes a song to a measured value.

### How we know the sync of a song

The first answer wins:

1. A choice by a user with the Editor role.
2. `SyncOffset` in the original `Pack.ini`.
3. A clear statement by the site that it came from.
4. Unknown: the song goes into the projection unchanged, and is marked.

- We do not guess. "Not stated" is not ITG.
- A choice can cover a whole pack at once.
- The database keeps the answer and its reason. The sync can be chosen again,
  because the original is there.

### Division of responsibility

- Grooverr: the convention of the files.
- The game: the delay of the machine, its screen and its sound (global offset).

## Alternatives considered

### Only write `SyncOffset` in `Pack.ini`

- DeadSync ignores it by default, and it cannot describe a mixed pack.

### Let the user correct songs in the game

- The file sync would bring the old file back, or overwrite the original
  ([ADR-0006](0006-file-sync-is-external.md)).

### One convention for all projections

- Simpler, and NULL is the true value. But a player who has tuned the game to ITG packs would find every
  song 9 ms off after the first projection.

### Measure the sync from the audio

- `null-or-die` can do this, but it reads all music, is not certain for every song, and was
  never used outside the game. It can be added later as one more answer, before "unknown".

### Correct every song to its measured value

- The tools are not made for that, and it would replace the maker's work.

## Consequences

- A corrected simfile is a copy, not a hardlink. It is small.
- DeadSync's own function changes the offset, and rounds it to 1 ms.
- A person who set the global offset by ITG songs must set it again once.
- Many packs do not state their sync, so many songs are unknown until somebody chooses.
