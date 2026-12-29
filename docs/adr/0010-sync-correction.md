---
status: accepted
date: 2026-12-29
---

# ADR-0010: ITG sync is corrected in the files

## Context

- Simfiles follow two sync conventions, 9 ms apart: NULL and ITG
  ([research](../research/9ms-sync.md)).
- `Pack.ini` can name the convention, but only for a whole pack. Many packs are mixed, and most say nothing.
- With default settings, DeadSync ignores that value.
- A change of `#OFFSET` does not change the chart hash. So hearts and scores stay.

## Decision

**The library has one sync: NULL, the true value. A user says that a pack or a song has ITG sync, and Grooverr takes 9 ms off.** There is no
setting for it.

- **For a song:** 9 ms off every `#OFFSET`, also those of single charts, in all `.ssc` and `.sm` files of its folder.
- **For a pack:** the same for each song that is not corrected yet. Then `Pack.ini` gets `SyncOffset=NULL`, which is now true.
- **A mixed pack:** correct its ITG songs one by one. The others stay as they are.
- **Only this one correction.** Grooverr moves a song by exactly 9 ms, or not at all. It never tunes one to a measured value.
- The original is kept, and can be restored ([ADR-0004](0004-original-files.md)).

### How we know the sync of a song

The first answer wins:

1. Grooverr corrected it: `NULL_SYNC`.
2. `SyncOffset` in `Pack.ini`.
3. A clear statement by the site that it came from.
4. Unknown.

- We do not guess. "Not stated" is not ITG. Grooverr corrects nothing by itself, also if a pack states ITG.
- In the API they are `NULL_SYNC` and `ITG_SYNC`. `NULL` alone would look like `null`, which means "not set" in JSON and in a filter.

### What the player must do

- **DeadSync shows a changed offset only after "Reload Songs/Courses".** By default (`FastLoad`), a normal start takes the song from its cache
  and does not look at the file. The answer of the API cannot know this, so the comments of the calls and the guide say it.
- A person who set the global offset of the game by ITG songs must set it again once.

### Division of responsibility

- Grooverr: the convention of the files.
- The game: the delay of the machine, its screen and its sound (global offset).

## Alternatives considered

### Only write `SyncOffset` in `Pack.ini`

- DeadSync ignores it by default, and it cannot describe a mixed pack.

### Let the user correct songs in the game

- DeadSync can move all offsets of a pack by 9 ms. But it needs the game, one pack after the other, and does not know what was done before.
- It stays possible. Grooverr sees a changed file at the next refresh.

### A setting: NULL, ITG or as published

- A player who has tuned the game to ITG packs would change nothing in the game. But then each library needs a decision that few can make, and
  a change of the setting changes thousands of files.

### A call that says "this pack has NULL sync"

- It would take a pack off the list of unknown ones, and changes only `Pack.ini`. Left out for now, because no song plays better after it.

### Measure the sync from the audio

- `null-or-die` can do this, but it reads all music, is not certain for every song, and was
  never used outside the game. It can be added later as advice for the user.

### Correct every song to its measured value

- The tools are not made for that, and it would replace the maker's work.

## Consequences

- DeadSync's own function changes the offset, and rounds it to 1 ms.
- Many packs do not state their sync, so many songs are unknown until somebody says it.
- If a user corrects a song that was NULL, it is 9 ms early, until it is restored.
