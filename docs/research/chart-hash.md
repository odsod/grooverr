# Chart hash

- The 16-digit hash that GrooveStats, ITGmania themes and DeadSync use to identify a
  chart. It is made from the steps and the tempo changes. See
  [DeadSync](deadsync.md) for the code.
- Title, pack, difficulty name and `#OFFSET` are not part of it
  ([measured](9ms-sync.md#measurements)).

## Duplicates in a real library

Measured 2026-12-28 on the untouched downloads of a test library: 16,181 songs, mostly from
StepManiaOnline. Only dance charts were compared.

**Songs that share a chart with a song in another pack:** 1,482 songs, in 698 groups. 621
groups have two songs, 68 have three, and 9 have four. They make 856 pairs:

| Charts of the two songs         | Pairs |
| ------------------------------- | ----- |
| All the same                    | 509   |
| One song has all, and some more | 307   |
| Some the same, some not         | 40    |

- In 9 of the 856 pairs, the titles are different.
- 25 more pairs are inside one pack.
- The offsets of 95 pairs differ by more than 10 ms, so one copy can be in better sync than
  the other.

**Same title and artist, but no shared chart:** 2,866 songs. These are other charts to the
same music. Title and artist were compared without case, signs and text in brackets.

## Copies in DeadSync

Read on 2026-12-28 in the source, commit `c0bff877`. Not tried in the game.

| Part of the game         | With several copies of a chart                            |
| ------------------------ | --------------------------------------------------------- |
| Hearts                   | Stored by chart. A copy with that chart is a favorite too |
| List of favorites        | Shows every copy                                          |
| Scores and grades        | Stored by chart, so the same for every copy               |
| Recently played, popular | Finds one song for each chart, so only one copy shows     |
| Playlists                | Name a folder, so one copy                                |

- A heart in the game sets one chart, not the whole song. A copy without that chart gets no
  heart there.

## Not checked

- If the audio of copies is the same.
- Charts that differ by only a few notes. They have different hashes.
