---
date: 2026-12-28
sources:
  - https://stepmaniaonline.net
  - https://github.com/concubidated/simfile-pack-search
---

# StepManiaOnline

- Site: https://stepmaniaonline.net (studied 2026-12-28)
- Method: DeadSync's `docs/content-browser.md` and source
  ([commit](deadsync.md)), and one download of the catalogue.

## Endpoints

From DeadSync's documentation. We tested the catalogue and the two pages.

| Path                    | Gives                               |
| ----------------------- | ----------------------------------- |
| `/api/packs`            | The catalogue as CSV                |
| `/api/packs/datatables` | Banners, dates, chart types         |
| `/api/search`           | Search by charter and song title    |
| `/pack/<id>`            | A pack's page, with its songs       |
| `/song/<id>`            | A song's page, with its levels      |
| `/download/pack/<id>/`  | The pack as a zip. Byte ranges work |

- The page of a pack has for each song: ID, title, artist, length, BPM, credit, steps types, and the lowest and highest level.
- The page of a song has also its pack, and each difficulty with its level. Checked 2026-12-29 with one song.
- The catalogue has 10,145 packs with: ID, name, song count, size, sync, type,
  substyle, minimum version.

## Load on the site

**Every request to `/download/pack/<id>/` counts as a download, `HEAD`
included.** DeadSync's rules:

- Fetch only after a person asks for it. Never send `HEAD`.
- Put byte ranges in as few requests as possible.
- Two reads of one pack wait for each other.
- A preview costs one to three requests. A single song costs one.

Each installation of Grooverr adds load to the site.

## Keyboard packs

| Type in the catalogue | Packs |
| --------------------- | ----- |
| `pad`                 | 3,002 |
| `keyboard`            | 2,383 |
| `itg`                 | 2,242 |
| `None`                | 2,130 |
| `ddr`                 | 233   |
| `mixed`               | 155   |

- According to DeadSync, the site stopped setting types years ago. For packs
  with no type, "Rip Packs" uses two more signs:
  - the name, such as "chordjack";
  - the Expert chart: hands in one row of twenty or more, or jumps in nearly
    half of the rows at 7 notes per second or more. None of 70 sampled pad
    charts crossed a limit.

## Source code of the site (2026-12-30)

The site is open source: [simfile-pack-search](https://github.com/concubidated/simfile-pack-search), a Django program. We read commit `313a726d` of
2026-11-13. The repository names no license, so we read it for facts and copy no code.

All calls of its API (`api/urls.py`):

| Path                    | Gives                                                                                                                        |
| ----------------------- | ---------------------------------------------------------------------------------------------------------------------------- |
| `/api/packs`            | The catalogue as CSV                                                                                                         |
| `/api/packs/datatables` | Banners, dates, chart types                                                                                                  |
| `/api/search/`          | Packs, with the titles of the songs that match. `type` is `title`, `artist`, `credit` or `pack`; `exact=1` is the whole name |
| `/api/chart/<id>`       | One chart: level, difficulty, notes, counts of steps, notes per second, key, song, and all packs that have it                |
| `/api/chart/key/<key>`  | The same, by the key of the chart                                                                                            |

- **No call gives the levels of many songs.** `/api/search/` gives no levels.
- **The page of a pack** has the lowest and highest level of each song ("Meter Range"), and for the whole pack the number of charts at each level, in the
  code of its diagram. Seen on 2026-12-30 on two pages. The difficulties, and the levels between, are only on the page of each song.
- A song keeps also a transliterated title and artist, a credit as a list, and its banner.
- A pack keeps also a second name, a SHA-1 of its zip, authors, a source, comments and a number of downloads. We did not check where the site shows them.
- `substyle` is `technical`, `mods`, `stamina`, `dump` or `all around`.
- The key of a chart comes from `#CHARTKEY`, and starts with `X`. That looks like the key of Etterna, not the hash of ArrowCloud. Not checked.
