---
date: 2026-12-28
sources:
  - https://github.com/stepmania/stepmania
  - https://github.com/itgmania/itgmania
  - https://github.com/pnn64/deadsync
  - https://github.com/pnn64/rssp
---

# StepsType

Studied 2026-12-28. The value in a simfile that says which game and pads a chart is for, such as
`dance-single`. Our field is `steps_type`.

- In `.ssc` it is the tag `#STEPSTYPE` of a chart. In `.sm` it is the first value of `#NOTES`.
- There is no written standard. Each game has a list in its code.
- "Style" is another thing in these games: how the pads are used, such as single, versus or double.

## The lists

| Type               | Columns | For                       | StepMania | ITGmania | DeadSync |
| ------------------ | ------- | ------------------------- | --------- | -------- | -------- |
| `dance-single`     | 4       | One pad                   | Yes       | Yes      | Yes      |
| `dance-double`     | 8       | One player on two pads    | Yes       | Yes      | Yes      |
| `dance-couple`     | 8       | Two players, own steps    | Yes       | Yes      | Yes      |
| `dance-routine`    | 8       | Two players, shared steps | Yes       | Yes      | Yes      |
| `dance-solo`       | 6       | One pad with six arrows   | Yes       | Yes      | No       |
| `dance-threepanel` | 3       | One pad with three arrows | Yes       | Yes      | No       |
| `pump-single`      | 5       | One pad                   | Yes       | Yes      | Yes      |
| `pump-double`      | 10      | One player on two pads    | Yes       | Yes      | Yes      |
| `pump-couple`      | 10      | Two players, own steps    | Yes       | Yes      | Yes      |
| `pump-routine`     | 10      | Two players, shared steps | Yes       | Yes      | Yes      |
| `pump-halfdouble`  | 6       | The middle of two pads    | Yes       | Yes      | No       |
| `lights-cabinet`   |         | The lights, not a player  | Yes       | Yes      | No       |

- Both StepMania and ITGmania also have six `techno-` types. That makes 18 in ITGmania and 8 in
  DeadSync.
- Only StepMania has 20 more: `kb7-single`, `ez2-single`, `ez2-double`, `ez2-real`, `para-single`,
  `ds3ddx-single`, six `bm-`, two `maniax-`, two `pnm-` and four `kickbox-` types. That makes 38.

## How they read it

- **ITGmania** ignores capitals. It keeps the text of a type that it does not know.
- **DeadSync's parser**, `rssp`, ignores capitals and reads `dance_single` as `dance-single`. **It
  leaves out a chart with any other type,** and says nothing. So its list of charts does not show
  what is in the file.

## In real files

The first simfile of each song folder in a library of 292 packs, 18,148 files:

| Type               | Charts |
| ------------------ | ------ |
| `dance-single`     | 44,812 |
| `dance-double`     | 11,771 |
| `dance-solo`       | 639    |
| `dance-couple`     | 310    |
| `lights-cabinet`   | 186    |
| `pump-single`      | 173    |
| `dance-threepanel` | 130    |
| `pump-double`      | 125    |
| All others         | 34     |

- About 1,000 charts, 2 in 100, have a type that DeadSync leaves out.
- **Some types are in no list:** `iidx-single7`, `bm-single`, `para-versus` and `kb1-single`. So a
  fixed set can never be complete.
- No file has `kb7-single`. The type does not tell if a pack is for keyboard, because those charts are
  mostly `dance-single` ([StepManiaOnline](stepmaniaonline.md#keyboard-packs)).

## Method

- StepMania: `g_StepsTypeInfos` in `src/GameManager.cpp`, branch `5_1-new`, commit `7cbaff8ce2dc`.
- ITGmania: the same file, branch `release`, commit `8a3bf8884acd`, and `src/Steps.cpp`.
- DeadSync: `supported_stepstype_lanes_bytes` in `crates/rssp-core/src/meta.rs` and its use in
  `crates/rssp/src/analysis.rs`, `rssp` commit `24def14`.
- Files: a script read the tags as text, without a parser. For a folder with `.ssc` and `.sm`, it read
  the `.ssc`.
- Not checked: what the games show for a song that has only charts of an unknown type.
