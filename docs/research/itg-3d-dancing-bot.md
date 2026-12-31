---
date: 2026-12-31
sources:
  - https://github.com/ambisinister/itg-3d-dancing-bot
  - https://planetbanatt.net/articles/itg_ratings
  - https://github.com/pnn64/rssp
---

# itg-3d-dancing-bot

- A 3D figure that dances an ITG chart, and a rating of the chart from its movement. MIT, in JavaScript, with no library for the rating.
- Read and measured on 2026-12-31 at commit `de85f73` of 2026-12-27, the newest one. Its history starts on 2026-12-25.

## How it rates

1. `solver.js` finds the foot for each arrow: the path with the least discomfort. `motion.js` finds where the foot lands on the panel. Together about 60 KB.
2. `rating.js` takes only the landings. For each second it adds up five numbers: speed of a foot, its speed with the distance, its way to the front or back, two panels with one foot, and
   a panel that the other foot was on.
3. The hardest stretches and the tiredness, which fades, become one level. 12.0 to 12.99 is a 12.

- It has three sets of weights: `tech`, `stamina`, and `combined` for both. All are for `dance-single`.
- Its author reports for `combined`: 73% exact and 99.8% within one level, on songs outside the fit.
- Its author names as limits: charts that are hard to read or to time look too easy, and charts with many turns are rated too low.

## Its formula with the feet of `rssp`

`rssp` at `602e08d` gives the foot of each arrow (`compute_note_annotations`).

**Method:**

- `dance-single` charts with 50 rows or more, each chart hash once, without names that say `xmod`, `no cmod` or `gimmick`. A foot is in the middle of its panel, or between its two panels.
- "Exact": the rating, rounded down, is the level of the step artist.
- The weights of the original do not fit these feet: with `combined`, ratings are 4.5 levels too high in the median. So we fitted them again with its own script, `tools/body-rating.py`, in the
  form of `combined`: 2,365 charts from ITL Online 2023 and 2024, and Stamina RPG 6 to 8.

**Packs outside the fit:**

| Packs                                   | Charts | Rated by       | Exact | Within one |
| --------------------------------------- | ------ | -------------- | ----- | ---------- |
| ITL Online 2022 and 2025, level 7 to 15 | 564    | Feet of `rssp` | 62%   | 99%        |
|                                         |        | Only the speed | 57%   | 99%        |
| Stamina RPG 4, 5 and 9, level 9 to 20   | 622    | Feet of `rssp` | 63%   | 99%        |
|                                         |        | Only the speed | 61%   | 99%        |

**The same charts with the original, a small random sample:**

| Packs                    | Charts | Rated by             | Exact | Within one |
| ------------------------ | ------ | -------------------- | ----- | ---------- |
| ITL Online 2022 and 2025 | 102    | Feet of `rssp`       | 57%   | 100%       |
|                          |        | Original, `combined` | 68%   | 99%        |
| Stamina RPG 4, 5 and 9   | 79     | Feet of `rssp`       | 67%   | 98%        |
|                          |        | Original, `combined` | 57%   | 84%        |

- Where the original says 7 or more (430 charts of all kinds), the two are 0.15 apart in the median, and 92% are less than one level apart.
- **By rating,** on packs with ITG levels: from 5 to 7, 80% are within one level. From 7 to 9 it is 92%, and from 9 to 18, 98%.
- **DDR packs,** with a fit that also had In The Groove 1 to 3 and Rebirth: level 11 to 12 is rated 3.0 lower in the median, and 13 to 15 is 4.3 lower. Up to level 8, the median is less than half a
  level away.
- **Time:** `rssp` read and measured 43,143 charts in 2.2 s with 16 threads. The original took 1.2 s for a chart in the median, with 24 at the same time on 32 threads.

## Not checked

- We chose this fit after we had seen the results of the packs outside it, so the numbers can be a little too good.
- The sample for the original stopped at a time limit, so it can lack long charts.
- If the feet of `rssp` or those of the original are nearer to a real player.
- Doubles.
