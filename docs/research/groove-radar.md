---
date: 2026-12-31
sources:
  - https://remywiki.com/GROOVE_RADAR
  - https://yuisin.com/ddr/tips/rader200.html
  - https://github.com/openitg/openitg
  - https://github.com/itgmania/itgmania
  - https://github.com/Simply-Love/Simply-Love-SM5
  - https://github.com/pnn64/deadsync
  - https://github.com/pnn64/rssp
---

# Groove Radar and streams

How DDR, In The Groove, ITGmania and DeadSync measure "stream". Studied 2026-12-31.

## Two things have the same name

- **Stream of the radar:** the average density of the whole chart, for each minute or second. DDR invented it, and the others copied it.
- **Stream of the players:** an unbroken run of fast steps, counted in measures with at least 16 steps. It comes from the stamina players of ITG.

| Where                                      | Stream is                                                   | Uses the tempo |
| ------------------------------------------ | ----------------------------------------------------------- | -------------- |
| DDR, radar                                 | Steps in a minute, on average                               | Yes, by time   |
| OpenITG, radar                             | Notes in a second / 7, at most 1                            | Yes, by time   |
| ITGmania, radar                            | Notes in a second / 7, without a limit                      | Yes, by time   |
| DeadSync, radar                            | Notes in a second / 7                                       | Yes, by time   |
| Simply Love for ITGmania, breakdown        | Measures with 16 steps or more                              | No             |
| DeadSync and `rssp`, breakdown and percent | Measures with 16 steps or more                              | No             |
| Measure counter of Simply Love, DeadSync   | Measures with 8, 12, 16, 24 or 32 steps: the player chooses | No             |

## DDR

- `density = 60 * (steps + shock arrows) / length in seconds`, rounded down.
- Up to 300: `density / 3`. Above, for singles: `(density - 139) * 100 / 161`. Above, for doubles: `(density - 183) * 100 / 117`.
- So 300 steps in a minute are 100, and the value can go above 200.
- Its own word for it is 全体密度, "density of the whole". A run and evenly spread steps with the same count have the same value.
- These formulas are the work of players. Konami has not published them, as far as we found.
- **Check:** RemyWiki gives 143 for MAX 300, Single EXPERT. Our file of it has 555 steps. With a length of 90 s, the formula gives 143 too.

## In The Groove

- The code of the arcade game is not public. OpenITG, an open copy of its engine, is the nearest that we can read (commit `f2c129fe65`).
- `GetStreamRadarValue`: `(tap notes + hold notes) / seconds / 7`, and at most 1. A jump is two notes.
- It has no count of measures.

## ITGmania

Commit `8a3bf8884a`.

- **Radar:** `CalculateRadarValues` in `NoteDataUtil.cpp` has `(total_taps / fSongSeconds) / 7`, as OpenITG, but without the limit. StepMania has the same line.
- **Measures:** `MeasureInfo.cpp` counts the steps of each measure of 4 beats, and the notes in a second for each. A jump is one. It does not say what a stream is.
- **The theme decides that.** Simply Love (commit `dd06138b15`) calls `GetStreamSequences(notesPerMeasure, 16)` for its breakdown and its totals. The comment there says "Assume 16ths".
- **Its measure counter lets the player choose** 8th, 12th, 16th, 24th or 32nd. With "8th", 8 steps in a measure are a stream.

## DeadSync

Commit `c0bff877`, with `rssp` at `602e08d`.

- **Radar:** `build_chart_radar_numerators` has the formula of the old engine, with one more note for each hold. The StepMania 3.95 theme shows it.
- **Measures:** `rssp` has `STREAM_THRESHOLD = 16`. It sorts measures into 16 to 19, 20 to 23, 24 to 31, and 32 or more. All else is a break.
- **Percent:** measures of stream / all measures, in the song selection. From 10% on, the page for stamina can show by itself.
- **It adapts to the tempo in one place, and only upward.** `zmod_params` uses 32, 24 or 20 steps in place of 16, and counts a measure as 2, 1.5 or 1.25. It does so if the tempo is
  constant and at least 20% of the chart is then stream. So a file that is written at half its tempo gets the right length.
- **Nothing does the opposite,** for a file at twice the tempo, whose runs are 8ths.

## What this means for a fast song

MAX 300 is at 300 BPM. A measure takes 0.8 s, and a run of 8ths has 8 steps in it. That is 10 steps in a second, as 16ths at 150 BPM.

| Chart                                       | Peak in a second | DDR formula | Notes in a second / 7 | Measures with 16 |
| ------------------------------------------- | ---------------: | ----------: | --------------------: | ---------------: |
| MAX 300, 10 (DDRMAX)                        |             10.0 |         138 |                  0.89 |               0% |
| MAX 300, 12 (ChinEDGE MEGAMIX 1)            |             10.0 |         178 |                  1.04 |               0% |
| Da Roots, 9 (In The Groove)                 |              7.7 |          77 |                  0.56 |               0% |
| Pandemonium, 13 (In The Groove)             |             11.0 |         189 |                  1.19 |               0% |
| I'll Remember, 10 (Starter Pack of Stamina) |              5.6 |         101 |                  0.72 |              89% |

- The DDR formula is used here with the length of the music file, so it differs a little from the game.
- **The radar of the games says that MAX 300 has much stream,** because it asks how dense the chart is. The count of measures says that it has none.
- **With 8 steps in a measure,** which is the "8th" of the measure counter, the 12 has 47% stream, the 10 has 9%, and its longest run is 33 steps. Counted in the simfiles.

## The density of the games says what speed says

Method: 37,486 `dance-single` charts of a mixed library with at least 100 steps and less than 10% hands. Rank correlation.

| Value                          | With the level | With the peak in a second |
| ------------------------------ | -------------: | ------------------------: |
| DDR formula                    |           0.90 |                      0.95 |
| Notes in a second / 7          |           0.90 |                      0.95 |
| Part of measures with 16 steps |           0.56 |                      0.57 |

- The radar of the games mostly says how hard a chart is. The measures say something of their own.

## The axes of the Grooverr Radar

Method: 37,889 `dance-single` charts of the same library, with the same limits. The edges are those of the [library PRD](../prd/library.md#grooverr-radar). Stream is that with 16
steps.

| Part of the charts at the edge  | Speed | Stream | Holds | Jumps | Twist | Tricks |
| ------------------------------- | ----: | -----: | ----: | ----: | ----: | -----: |
| Level 1 to 4                    |    0% |     0% |    4% |    3% |    4% |     0% |
| Level 5 to 8                    |    0% |     0% |    4% |    6% |    4% |     1% |
| Level 9 to 10                   |    0% |     0% |    6% |    4% |    2% |     2% |
| Level 11 to 12                  |    1% |     1% |    3% |    3% |    2% |     4% |
| Level 13 to 14                  |    2% |     3% |    1% |    3% |    2% |     5% |
| Level 15 and above              |   24% |    20% |    0% |    2% |    1% |     2% |
| Rank correlation with the level |  0.90 |   0.59 | -0.09 | -0.13 |  0.02 |   0.54 |

- Crossovers and footswitches have a rank correlation of 0.21 with each other.
- **Stream by time,** as [ADR-0045](../adr/0045-grooverr-radar.md#what-stream-is) counts it, on 17,014 charts of all kinds: 696 (4%) have more than with 16 steps alone, and none has less.
- MAX 300 then has 8% on level 10, and 45% on the level 12. Da Roots 9 stays at 0%. The parser counts some more measures in a chart than the count in the
  simfiles above, so its numbers are a little lower.

## Not checked

- The arcade code of DDR and In The Groove.
- What other themes for ITGmania show.
- How often files are written at twice their tempo. From level 9 on, 64 of 20,294 charts have a tempo that stays at 240 BPM or more, 5 steps or more in a
  measure on average, and less than 5% stream.
