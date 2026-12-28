# ADR-0010: One sync convention in a view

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

**Every song in a view has NULL sync. Originals keep the sync they were published
with.**

- For a song with ITG sync, the view gets a new simfile with 9 ms taken off every
  `#OFFSET`, also those of single charts. Audio and images stay hardlinks.
- `Pack.ini` in the view always says `SyncOffset=NULL`. The song then plays the
  same in both games, whatever their sync settings.
- **Only this one correction.** Grooverr takes off exactly 9 ms, or nothing. It never
  tunes a song to a measured value.

### How we know the sync of a song

The first answer wins:

1. A choice by a user with the Edit role.
2. `SyncOffset` in the original `Pack.ini`.
3. A clear statement by the source.
4. Unknown: the song goes into the view unchanged, and is marked.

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

### ITG as the one convention

- NULL is the true value, and both games convert to it.

### Measure the sync from the audio

- `null-or-die` can do this, but it reads all music, is not certain for every song, and was
  never used outside the game. It can be added later as one more answer, before "unknown".

### Correct every song to its measured value

- The tools are not made for that, and it would replace the maker's work.

## Consequences

- A corrected simfile is a copy, not a hardlink. It is small.
- A person who set the global offset by ITG songs must set it again once.
- Many packs do not state their sync, so many songs are unknown until somebody chooses.
