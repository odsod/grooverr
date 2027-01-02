---
date: 2027-01-02
sources:
  - https://github.com/itgmania/itgmania/blob/v1.3.0/src/NotesLoaderSMA.cpp
  - https://github.com/itgmania/itgmania/blob/v1.3.0/src/NotesLoaderSM.cpp
  - https://github.com/itgmania/itgmania/blob/v1.3.0/src/NotesLoader.cpp
---

# SMA

Studied 2027-01-02. The simfile format of StepMania AMX, a variant of StepMania that is mostly for Pump It Up. We found no text that describes it. So all of this is from the
code of ITGmania 1.3.0 that reads it, and from the seven `.sma` files of [one library](songs-filesystem.md).

- **ITGmania reads it,** after an `.ssc` and before an `.sm` or `.dwi`. DeadSync does not.

## The format

An `.sm` with more tags. The notes are the same. What differs:

| What                        | `.sm`            | `.sma`                                             | `.ssc`             |
| --------------------------- | ---------------- | -------------------------------------------------- | ------------------ |
| Offset, tempo and stops     | One for the song | One for each chart, in the tags before its `NOTES` | One for each chart |
| Place of a change           | Beats            | Rows with an `r`, such as `384r`, or beats         | Beats              |
| Changes of the scroll speed | No               | `SPEED`                                            | `SPEEDS`           |
| Notes that do not count     | Single notes     | `FAKES`, for a part of the chart                   | `FAKES`            |
| How much a step counts      | No               | `MULTIPLIER`                                       | `COMBOS`           |
| Beats in a measure          | `TIMESIGNATURES` | `BEATSPERMEASURE`                                  | `TIMESIGNATURES`   |
| Parts that are skipped      | Negative values  | Negative values                                    | `WARPS`            |

- **`ROWSPERBEAT` says how many rows a beat has.** It is 192 in all seven files. From the second one on, it also marks the start of the next chart.
- **The tags of the song come first,** with an offset and a tempo of their own. Each chart has its own after that.
- ITGmania does not know `SPDAREAS`, `DISC` and `INTRO`, and ignores `METERTYPE`.

## Real files

- **All 40 charts are for Pump It Up:** 32 `pump-single` and 8 `pump-double`. None is for four arrows.
- In 6 of the 7 files, the charts do not all have the same offset, tempo and stops.
- 5 of the 7 files have a negative tempo or stop.

## What a conversion would need

- **An `.ssc`, and not an `.sm`.** An `.sm` has one offset and tempo for all charts, so most of these files would lose some.
- **Negative values must become `WARPS`.** That is the hard part. ITGmania does it while it reads (`ProcessBPMsAndStops`).
- All else has a tag of its own in an `.ssc`.
- **It helps few people:** the songs here are only for Pump It Up, and ITGmania plays them as they are. So Grooverr does not convert an `.sma`
  ([ADR-0044](../adr/0044-convert-dwi.md#not-now)).

## Not checked

- The code of StepMania AMX, and what it does with the tags that ITGmania does not know.
- How many `.sma` files there are in other libraries, and if some are for four arrows.
- If each of these songs plays right in ITGmania.
