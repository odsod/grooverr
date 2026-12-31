---
status: done
done: 2026-12-31
design:
  - ../adr/0044-convert-dwi.md
  - ../prd/library.md
  - ../prd/discovery.md
---

# Plan: Convert old simfiles

Issue: [#126](https://github.com/odsod/grooverr/issues/126)

## Goal

- A song with only a `.dwi` can be played in DeadSync.

## Scope

- The converter, ConvertSong, ConvertPack, and downloads. What is left out is in [ADR-0044](../adr/0044-convert-dwi.md#not-now).

## Steps

1. **Design:** research, ADR, and the changes to the other documents.
2. **Converter:** the crate `grooverr-dwi`.
3. **Scan:** a pack with only old simfiles is in the library.
4. **Files and API:** ConvertSong and ConvertPack, with restore and sync.
5. **Downloads:** convert before the pack comes into the library.

## Open questions

- None.

## Done when

- `mise run build` passes, and `mise run criteria` shows AC-27 to AC-29 of the library and AC-28 of discovery as proven.
- The converter gives the notes that the text of the format says for all public files of the [research](../research/dwi.md).
- Each error in a large number of real files is a fault in the file.

## Progress log

Newest first.

- 2026-12-31: The converter was run over a real library too, and DeadSync reads all that it made. Each error was looked at: no steps, a tempo of 0, a stop below
  0, a step of solo in a chart for one pad, and a hold mark in a wrong place. ITGmania takes some of these with a guess, and we do not.
- 2026-12-31: The converter is not too strict: of 993 more public files, only 10 give an error, and those have no steps. DeadSync reads all others, with no
  difference from Grooverr.
- 2026-12-31: All steps are built.
- 2026-12-31: The converter gives the right notes, tempo and stops for all 681 public charts.
- 2026-12-31: The maintainer chose: downloads convert by themselves, solo charts are written, and the converter is a crate of its own.
