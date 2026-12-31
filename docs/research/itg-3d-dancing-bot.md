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

- `measure` of `grooverr-deadsync` reads the packs, and [`fit.py`](../../crates/movement-rating/fit/fit.py) fits and tests. The commands are at the top of each.
- `dance-single` charts with 50 steps or more and less than 10% hands, each chart hash once, without names that say `xmod`, `no cmod` or `gimmick`. A foot is in the middle of its panels.
- "Exact": the rating, rounded down, is the level of the step artist.
- The weights of the original do not fit these feet: with `combined`, ratings are 4.5 levels too high in the median. So we fitted them again, in the form of `combined`, to 1,628 charts
  from ITL Online 2023 and 2024 and from Stamina RPG 6 to 8.
- **Arrows in a warp are left out.** `rssp` gives them too, at the time where the warp starts, so they would look like very fast steps.
- The fit gives no weight to the speed with the distance, so we left it out.

**Packs outside the fit:**

| Packs                                   | Charts | Rated by       | Exact | Within one |
| --------------------------------------- | ------ | -------------- | ----- | ---------- |
| ITL Online 2022 and 2025, level 7 to 15 | 629    | Feet of `rssp` | 62.0% | 99.4%      |
|                                         |        | Only the speed | 57.2% | 98.4%      |
| Stamina RPG 4, 5 and 9, level 9 to 20   | 707    | Feet of `rssp` | 61.5% | 99.6%      |
|                                         |        | Only the speed | 59.0% | 99.6%      |

**The same charts with the original, a small random sample:**

| Packs                    | Charts | Rated by             | Exact | Within one |
| ------------------------ | ------ | -------------------- | ----- | ---------- |
| ITL Online 2022 and 2025 | 102    | Feet of `rssp`       | 55%   | 100%       |
|                          |        | Original, `combined` | 68%   | 99%        |
| Stamina RPG 4, 5 and 9   | 79     | Feet of `rssp`       | 66%   | 97%        |
|                          |        | Original, `combined` | 57%   | 84%        |

- Where the original says 7 or more (427 charts of all kinds), the two are 0.15 apart in the median, and 93% are less than one level apart.
- **By rating,** on these packs and In The Groove 1 to 3 and Rebirth: from 5 to 7, 80% are within one level. From 7 to 9 it is 91%, from 9 to 18, 98%, and from 18 up, 92%.
- **Very hard charts are less exact.** Stamina RPG 4, 5 and 9 at all levels, rated 7 or more (1,038 charts): 60.8% exact and 95.9% within one. For level 21 to 25 it is 89.9% within one
  (268 charts), and from 26 up 79.4% (63 charts).
- **DDR packs:** in the median, charts of level 7 to 8 are rated 0.2 lower, of 9 to 10 0.9 lower, of 11 to 12 3.0 lower, and of 13 to 15 4.0 lower.
- **Time:** `rssp` read and measured 43,143 charts in 2.2 s with 16 threads. The original took 1.2 s for a chart in the median, with 24 at the same time on 32 threads.

## What a difference means

A rating close to the level does not show that a difference from the level means something. So we tested that apart.

- **Not fitted too closely:** the typical error is 0.51 on charts in the fit and 0.55 on charts outside it. With 12 random samples of the same charts, a rating moves by 0.04 in the median.
- **Between scales it works:** 11 charts are in a pack with ITG levels and in a pack with levels 3 to 5 higher. For 9 of them the rating is the ITG level, and for 2 it is one off. 3 of the 11 were in the fit.
- **Within one level it says little.** Titles of ITL Online have points, which no fit used. For two charts of the same level, we looked if the one with the higher rating has more points. Chance is 50%.

| Packs           | Rated by             | Exact | 0.25 to 0.5 apart | 0.5 to 1 apart | More than 1 apart |
| --------------- | -------------------- | ----- | ----------------- | -------------- | ----------------- |
| ITL Online 2024 | Feet of `rssp`       | 70%   | 52%               | 53%            | 57%               |
|                 | Original, `combined` | 71%   | 53%               | 56%            | 64%               |
| ITL Online 2025 | Feet of `rssp`       | 58%   | 55%               | 57%            | 64%               |
|                 | Original, `combined` | 64%   | 57%               | 61%            | 66%               |

- 788 charts that both could rate. ITL Online 2024 was in our fit.
- The points can also say how hard it is to score well, which the rating does not say. So this is a hint, and no proof. A test with players who compare two charts is missing.
- The feet of the original help a little. Both differ from the level in the same direction (rank correlation 0.93), so the feet are not the main limit.

## Not checked

- We chose this form of the fit after we had seen results of the packs outside it, so the numbers can be a little too good.
- The sample for the original stopped at a time limit, so it can lack long charts.
- If the feet of `rssp` or those of the original are nearer to a real player.
- Doubles.
