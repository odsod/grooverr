---
date: 2026-12-31
sources:
  - https://github.com/etternagame/etterna/tree/master/Docs/legacy/SimfileFormats/DWI
  - https://github.com/stepmania/stepmania
  - https://github.com/itgmania/itgmania
  - https://github.com/etternagame/etterna
  - https://github.com/uvcat7/ArrowVortex
  - https://github.com/noahm/simfile-parser
---

# DWI

Studied 2026-12-31. The simfile format of Dance With Intensity, a game from before StepMania. Many old packs have only a
`.dwi`.

- StepMania, ITGmania, Etterna and ArrowVortex read it. DeadSync does not.
- The text that came with the game describes the format. Etterna has a copy of it.

## The format

A list of tags, `#NAME:value:value;`, as in an `.sm`.

| Tag                                  | Meaning                                                                               |
| ------------------------------------ | ------------------------------------------------------------------------------------- |
| `#TITLE`, `#ARTIST`, `#GENRE`        | Text                                                                                  |
| `#FILE`, `#CDTITLE`                  | A path, often of the computer of the maker                                            |
| `#GAP`                               | Milliseconds of music before the first beat. An `.sm` has seconds with the other sign |
| `#BPM`, `#CHANGEBPM` or `#BPMCHANGE` | The tempo, and its changes as `place=bpm`                                             |
| `#FREEZE`                            | Stops as `place=milliseconds`                                                         |
| `#SAMPLESTART`, `#SAMPLELENGTH`      | Milliseconds, seconds with a point, or `m:ss`. A `+` counts from the first beat       |
| `#SINGLE`, `#DOUBLE`, `#COUPLE`      | A chart: difficulty, level, steps, and the steps of the second pad                    |
| `#SOLO`                              | A chart for six arrows                                                                |

A place is a number of sixteenths of a measure, so 4 is one beat.

### Steps

- A character is a step, and then the time goes on by 1/8 of a measure.
- The digits are the keys of a number pad: `2` down, `4` left, `6` right, `8` up, and `1`, `3`, `7`, `9` for the two arrows beside them.
  `0` and `5` are no step. `A` is up and down, `B` is left and right. `C` to `M` have the two extra arrows of solo.
- Brackets change how far the time goes on: `(...)` 1/16, `[...]` 1/24, `{...}` 1/64, `` `...' `` 1/192.
- `<...>` is one jump of all steps in it. In older files it meant 1/192. A `0` in it shows the old meaning, because a jump needs none.
- `8!8` starts a hold: the steps after the `!` are held. The next step on the same arrow ends it.

## How the games read it

**Method:** the note parser of each was compiled with small stubs for the rest of its game, with the parser as of these commits: StepMania `6dcb310c21`, ITGmania `d2bf2bddfe`, Etterna `71991a707c`, ArrowVortex `ebc0ecac0a`. A reader written only from the text of the format gave the
expected notes. The input was the 681 charts in the 79 `.dwi` files of `simfile-parser` (`f7ff6e3`), and 11 small cases of our own.

| Reader      | The 681 charts                                 | Our own cases                                                         |
| ----------- | ---------------------------------------------- | --------------------------------------------------------------------- |
| StepMania   | As the text says                               | Skips every second character in `<>`                                  |
| ITGmania    | As the text says                               | The same                                                              |
| ArrowVortex | As the text says                               | Differs on the old `<...0...>`, on `<4!46>` and on a hold with no end |
| Etterna     | As the text says, but it cannot read `#COUPLE` | Right for `<>`                                                        |

- **StepMania and ITGmania have a mistake in jumps:** `<46>` gives only left, and `<46A>` has no right.
- One song has both formats. All 566 notes of its `.dwi` are in its `.sm`, which only has 39 mines more.

## In real files

- 78 of the 79 files have no `#FILE`. The games then take a sound file from the folder. DeadSync finds only an `.ogg` this way.
- 124 of the 681 charts are for solo, which DeadSync does not play ([steps type](steps-type.md)).
- No chart has `<>`, and only 4 have holds. So these files do not prove those parts.

### More files

A code search on GitHub for `extension:dwi` gave 20 more public repos, with 993 different `.dwi` files. They have 4,914 charts with steps, of
which 1,480 have `<>`.

- The converter of Grooverr gives the notes that the text of the format says for all of them: 2,313,644 notes, of which 115,789 are holds.
- StepMania and ITGmania read 1,478 charts in another way, each with `<>`. So their mistake is in nearly every chart that has it.
- ArrowVortex reads 20 in another way: 19 with a hold in `<>`, and one with the old `<...0...>`.
- 10 files have no steps. No file has an unknown step, a hold without an end, or a wrong tempo.

## Code that exists

- `simfile-parser` (TypeScript) says MIT in its `package.json`, but has no license file. It reads no solo and no `<>`.
- No converter as a library, and no Rust crate that reads `.dwi`, was found.

## Not checked

- The game itself. It is not open source.
- Background scripts and images in titles.
