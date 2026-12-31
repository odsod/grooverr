---
date: 2026-12-29
sources:
  - https://zenius-i-vanisher.com
---

# Zenius-I-vanisher

- Site: https://zenius-i-vanisher.com (checked 2026-12-29)
- Simfiles for the official DDR games, and packs from users.

## Grooverr does not read it (2026-12-31)

- Its `robots.txt` allows only Googlebot, and [it blocks programs](#a-block-2026-12-30). We respect that.
- What only this site had: 466 of 11,027 packs, most of them lists of official games and old packs of users, and the only two top lists of single songs.
- If its owner allows programs one day, this note has what a reader needs.

## Structure

- **Every simfile that we saw belongs to a category.** A category is a game, such
  as "Dance Dance Revolution (AC) (Japan)", a user's pack, such as "7guys1pack",
  or one user's loose songs, such as "thomas20080k's Simfiles".
- The list of user categories has about 1,150 entries.
- A category page has songs with their difficulties, and a "Download Pack" link
  when the category has a pack archive. Some categories have no such link.
- Search uses `songtitle` and `songartist` form fields. It returns songs with
  their levels and category. The list of categories is in `<option>` values on
  the simfiles page.

## Access

HTML pages under `/v5.2/`. We found no API. No login was needed.

| Path                                          | Gives                                     |
| --------------------------------------------- | ----------------------------------------- |
| `simfiles.php?category=latest-user`           | Latest songs, with artist, category, age  |
| `simfiles.php?category=simfiles`              | All categories, in `<option>` values      |
| `simfiles.php?category=top-official`          | The official songs with most downloads    |
| `simfiles.php?category=top-user`              | The same for the songs of users           |
| `POST simfiles_search_ajax.php`               | Songs that match `songtitle`/`songartist` |
| `viewsimfilecategory.php?categoryid=<id>`     | The songs of a category                   |
| `viewsimfile.php?simfileid=<id>`              | One song: BPM, files, levels              |
| `download.php?type=ddrpack&categoryid=<id>`   | 302 to the pack zip                       |
| `download.php?type=ddrsimfile&simfileid=<id>` | One song zip                              |

- Pack zips have song folders at the root, sometimes with a loose file, and no
  pack folder. A one-song pack archive looks like a song archive, so the release
  type says which it is.
- A category without "Download Pack" returns an HTTP 200 HTML page from the
  download path instead of a zip.
- A page without the expected markers means the site changed. The text has HTML
  entities, such as `Fred&#039;s`.
- **A chart can have no level** (2026-12-29). The page of a pack then has `M` or `P` in its place (8 of the 422 charts in category 1452), and for the same
  `M` the page of the song has `Missing`, and the search `-`. We think that `P` is a chart that is not done.
- **No page lists new packs, and a category has no date** (2026-12-29). The latest page has 100 songs in 24 categories, the newest first, with ages
  such as `10.6 hours ago`, `1.9 days ago` and `1.5 weeks ago`. So it shows which packs got a song in the last days, and not which are new.
- `robots.txt` disallows all agents except Googlebot.
- A song download has no byte ranges: a request for 100 bytes gave the whole file (one song, 2026-12-29).
- **The two top lists** (2026-12-29) have 100 songs each, with title, artist, category and number of downloads, the most first. The numbers are of all
  time. The first official song had 48,920, and the first of a user 26,543.

## A block (2026-12-30)

- **The site answered programs at 11:30 UTC, and refused them in the evening of the same day.** Each page, also `robots.txt`, then gave status 403 with the header
  `cf-mitigated: challenge`. That is a check of Cloudflare, which needs a browser that runs scripts.
- A browser on the same connection got the pages, without a login. So a login does not help.
- Another name of the program (`User-Agent`) changed nothing: 403 with the name of a browser and with our own.
- The cookie that a browser gets for the check (`cf_clearance`) is good for 30 minutes if the owner chose nothing else
  ([Cloudflare](https://developers.cloudflare.com/waf/tools/challenge-passage/), read 2026-12-30). So it cannot carry a reading once a day.
- Why it began, and if it is for everybody, we do not know.
