---
date: 2027-01-01
sources:
  - https://github.com/itgmania/itgmania
---

# ITGmania: sync

- Read in the source, commit `8a3bf8884acdcb69363f7f0ea592138e398c71e4`. Not tried in the game.
- The two conventions, NULL and ITG: [9 ms sync](9ms-sync.md). The other game: [DeadSync: sync](deadsync-sync.md).

## What moves the notes

| Value         | Is for          | Is in                                  | Default                       |
| ------------- | --------------- | -------------------------------------- | ----------------------------- |
| `#OFFSET`     | A song or chart | The simfile                            | 0                             |
| Pack offset   | A pack          | `SyncOffset` in `Pack.ini`: 0 or -9 ms | -9 ms if the pack states none |
| Global offset | The machine     | `GlobalOffsetSeconds`                  | -8 ms                         |

## The pack offset

- **It always counts.** There is no option to turn it off (`src/Group.cpp`).
- `SyncOffset` is `NULL` or `ITG`, in capitals. Another value gives a warning and counts as not stated.
- A `Pack.ini` without `Version` is ignored.
- **A pack that states nothing counts as ITG.** The option "Default Sync Offset" changes this for all such packs, and loads the songs again.
- There is no value for one song. A mixed pack cannot be described.
- It is kept apart from `#OFFSET`, and is never written into a simfile (`m_fBeat0GroupOffsetInSeconds`).
- Themes can read it with `GetSyncOffset`.

## How a player changes the sync

All in `src/AdjustSync.cpp`, except the editor:

| Way              | Changes               | By                                                                 |
| ---------------- | --------------------- | ------------------------------------------------------------------ |
| AutoSync song    | The song              | The mean of 24 steps of the player, if they spread less than 30 ms |
| AutoSync machine | The global offset     | The same                                                           |
| AutoSync tempo   | Offset, tempo, stops  | All steps of a play, at its end                                    |
| The editor       | The song or one chart | 20 ms, or 1 ms with the key for fine steps                         |

- The result is saved after the song, or taken back. Not in courses.
- **To save writes the whole song again,** as `.ssc`, and as `.sm` too if no chart has its own timing. It keeps a `.old` copy.
- **It cannot measure the sync from the music,** and has no tool for a whole pack.

## Not checked

- What themes, such as Simply Love, show or add.
