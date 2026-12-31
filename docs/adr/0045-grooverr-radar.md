---
status: proposed
date: 2026-12-31
---

# ADR-0045: The Grooverr Radar shows the character of a chart

## Context

- Two charts of the same level can be about different things: one is a long run, and the other is jumps and crossovers. The numbers of a chart say so, but nobody sees it
  at a glance.
- The Groove Radar of DDR, which In The Groove, ITGmania and DeadSync copied, has five axes: Stream, Voltage, Air, Freeze and Chaos. Their Stream follows the level, and none is
  about the feet ([research](../research/groove-radar.md)).
- `rssp` already counts all steps and techniques of a chart ([ADR-0007](0007-build-on-deadsync.md)).

## Decision

**A radar of our own, with six axes that say what a chart is about, and not how hard it is.**

### How each axis is calculated

| Axis       | Value, from `Chart.stats`                                                         |
| ---------- | --------------------------------------------------------------------------------- |
| **Speed**  | `peak_notes_per_second`                                                           |
| **Stream** | `timed_stream_measure_count / measure_count`                                      |
| **Holds**  | `(hold_count + roll_count) / step_count`                                          |
| **Jumps**  | `jump_count / step_count`                                                         |
| **Twist**  | `crossover_count / step_count`                                                    |
| **Tricks** | `(footswitch_count + sideswitch_count + jack_count + bracket_count) / step_count` |

- **Each axis has a fixed outer edge,** the same for all charts, in the [library PRD](../prd/library.md#grooverr-radar). The place on the axis is `value / edge`, and at most 1.
- **An edge is where few charts are** ([research](../research/groove-radar.md#the-axes-of-the-grooverr-radar)). Only from level 15 on do many reach those of Speed and Stream.
- **All but Speed are parts of a whole,** so a longer chart does not get a larger shape. Speed stays, because the same steps feel different at another speed.
- **Zero is not in the center but on a small ring.** Else a chart with a zero between two values falls apart into spikes.
- **The order of the axes** has most of those beside each other that come together, such as Speed and Stream, or Jumps and Twist. So shapes are whole.
- **Not set is not zero.** An axis without its counts is not known, and the shape is open there.

### What stream is

- **A measure is stream if it has 16 steps, or if it has 8 and takes one second or less.** The second is the case from 240 BPM on.
- A fast song has its runs in eighths, which feel like sixteenths at half the tempo. DeadSync and Simply Love count only measures with 16 steps, and see no stream there.
- **It is a field of its own,** `timed_stream_measure_count`, because it needs the time of each measure. `stream_measure_count` and `stream_breakdown` stay as DeadSync
  has them ([ADR-0003](0003-upstream-formats-first.md)).
- It follows time and not the tempo in the simfile, so a song that changes its tempo is right in each part.

### Where it is calculated

- **The page calculates the axes,** and the API has only the counts. What follows from other fields is not a field ([ADR-0022](0022-api-schema.md)).
- The server counts stream by time when it reads a song. A change of that count raises the number of the reader ([ADR-0026](0026-database-migrations.md#the-index)).

## Alternatives considered

### The five axes of DDR

- Players know them, and DeadSync has the numbers. But its Stream follows the level, which is already on the page. And none shows crossovers or footswitches.

### Counts for each minute

- As DDR does. But a chart with the same steps at a higher tempo is then larger on each axis, and not only on Speed.

### The average density as an axis, or as Stream

- It follows the peak speed almost exactly, so there would be two axes for one thing.

### One axis for all technique

- Simpler. But crossovers and footswitches seldom come together, and a player often likes one and not the other. Jacks are in Tricks because few charts have
  them.

### Percentiles in place of fixed edges

- Each axis would be used fully. But the shape of a chart would change with the library it is in, and nobody could compare it with that of a friend.

### Stream as DeadSync counts it

- The number would be that of the game. But the radar would say "0%" for a chart that is full of runs, only because of how its tempo is written.

## Consequences

- **The level is still a part of the shape:** Speed, Stream and Tricks follow it. Holds, Jumps and Twist do not. So compare charts of about the same level.
- The radar cannot be compared with that of a game. It has its own name, and a popup explains each axis.
- Stream on the radar can be higher than the percent in DeadSync.
- Twist and Tricks are only as right as the feet of `rssp`, and exist only for `DANCE_SINGLE` and `DANCE_DOUBLE`.
- An edge or a formula is a promise to people who compare charts. A change needs a new reason, and changes the PRD.
- One measure is all or nothing: a chart with 15 steps in each has no stream.
