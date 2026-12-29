---
date: 2026-12-28
sources:
  - https://osu.ppy.sh
  - https://github.com/ppy/osu
---

# osu!

- Site: https://osu.ppy.sh. A rhythm game with maps made by its players.
- Read 2026-12-28 in the [source](https://github.com/ppy/osu), commit `fbbb469`. Not tried.

## What it models

| Thing         | Is                                                              |
| ------------- | --------------------------------------------------------------- |
| Beatmap set   | One song with its maps. Has the date added                      |
| Beatmap       | One map (chart). Has a hash, and the hash of the online version |
| Collection    | A named list of map hashes                                      |
| Score         | One play. Has the hash of the map                               |
| User settings | An offset for each map                                          |

- With both hashes it can tell that a map differs from the one online.
- A map can be hidden.
- Metadata has the original text and a version in Latin letters, the source, and tags.
