---
date: 2027-01-01
sources:
  - https://github.com/pnn64/deadsync
  - https://github.com/pnn64/null-or-die
---

# DeadSync: sync

- Read in the source, commit `f860d7c76130f512e5fbc5ef199a45bc3a600439`. Not tried in the game.
- The two conventions, NULL and ITG: [9 ms sync](9ms-sync.md). The other game: [ITGmania: sync](itgmania-sync.md).

## What moves the notes

These add up for each play (`deadsync-gameplay/src/runtime_init.rs`):

| Value            | Is for          | Is in                                  | Default                          |
| ---------------- | --------------- | -------------------------------------- | -------------------------------- |
| `#OFFSET`        | A song or chart | The simfile                            | 0                                |
| Pack offset      | A pack          | `SyncOffset` in `Pack.ini`: 0 or -9 ms | Not used                         |
| Global offset    | The machine     | `deadsync.ini`                         | -8 ms                            |
| Offset of player | A profile       | The profile, at most 100 ms            | Not used, needs a machine option |

Visual delay is apart from these. It is for the picture.

## The pack offset

| Option                | Default | Does                                                                |
| --------------------- | ------- | ------------------------------------------------------------------- |
| "Pack.ini Offsets"    | Off     | Off: `SyncOffset` is ignored for all packs                          |
| "Default Sync Offset" | NULL    | The value for packs that state none, only if the option above is on |

- There is no value for one song. A mixed pack cannot be described.
- **The list of songs marks NULL songs** with a colored right edge, only if "Pack.ini Offsets" is on. It is the value of the pack, and not of the song.

## How a player changes the sync

| Way                                  | Changes                                 | By                                                                 |
| ------------------------------------ | --------------------------------------- | ------------------------------------------------------------------ |
| F11 and F12 in a song                | The song. With Shift: the global offset | Steps                                                              |
| F6, AutoSync                         | The song or the machine                 | The mean of 24 steps of the player, if they spread less than 30 ms |
| "Sync" in the song menu              | A song or a pack                        | By hand, 1 ms at a time                                            |
| null-or-die, for a song              | A song                                  | The measured value, and a change by hand                           |
| null-or-die, for a pack or all packs | The songs that are sure enough          | The measured value                                                 |
| "Find Content" > Installed > START   | A pack                                  | 9 ms, ITG to NULL or back, or only the record in `Pack.ini`        |

- **A change of a song goes into its `#OFFSET`** in the simfile, to 1 ms, and a `.old` copy keeps the last state. A read-only folder is skipped.
- **The dialog of "Installed" also writes `SyncOffset`.** So the game adds nothing on top, and the same shift is not made twice.
  After it has measured an ITG pack, it moves the songs that it was not sure about by 9 ms, so that the record is true for each song.
- To write only the record is offered only if "Pack.ini Offsets" is on.
- "Find Content" takes a pack as ITG if StepManiaOnline does not say `null`.

## Measure with null-or-die

- **Nothing is measured by itself.** A player starts it, sees each song with its value and confidence, and then says yes or no.
- **For a pack it measures one chart per song,** and uses all cores.
- **Confidence limit: 80%.** Below it, a song of a pack is shown but not saved. For a single song it only warns.
- **It writes the measured value, and not 9 ms or nothing.** A song with 3.6 ms is moved by 4 ms. It does not say "NULL" or "ITG".
- **Results are kept in a cache.** They count as long as the simfile, the music and the options are the same. The simfile is always
  compared by its hash, and the music only if its time or size changed.
  A revision number in the code makes all of them old when the method changes.
- **MP3 needs care.** The music is decoded as in the game, with the silence at the start of the file. Another decoder moves the result.

### What another program can use

| Part                               | Is in                  | Can be used                                                             |
| ---------------------------------- | ---------------------- | ----------------------------------------------------------------------- |
| The measurement                    | `null-or-die-core`     | Yes. MIT, no dependencies. Takes sound and a function from beat to time |
| Ogg, MP3, FLAC, Opus and WAV       | `deadlib-audio-decode` | Yes                                                                     |
| The code between, cache and review | `deadsync-shell`       | No, it is the app                                                       |

What the measurement itself is worth: [9 ms sync](9ms-sync.md#null-or-die-2027-01-01).

## Not checked

- If the game shows a new `SyncOffset` of a file that another program changed without a reload.
