---
date: 2026-12-28
sources:
  - https://etternaonline.com
---

# Etterna Online

- Site: https://etternaonline.com (checked 2026-12-28 with one kind of API
  request; nothing downloaded)
- Packs for Etterna, a keyboard game.

## Pack API

`GET https://api.etternaonline.com/api/packs?limit=<n>&page=<n>`

- JSON with pages. No login was needed. 1,749 packs.
- Fields: `id`, `name`, `song_count`, `play_count`, `size`, `contains_nsfw`,
  `tags`, banner, `download` (zip) and `magnet`.
- Skill ratings: `overall`, `stream`, `jumpstream`, `handstream`, `jacks`,
  `chordjacks`, `stamina`, `technical`.
- `robots.txt` of the API host disallows nothing.

## Lists, songs and files (2026-12-29)

- 1,750 packs. `sort` takes `name`, `popularity`, `overall`, `date` and others, with `-` for the other direction. A wrong one gives an error that names
  the allowed ones. `filter` takes `tags`, `search` and `keyCount`, such as `filter[search]=stream`.
- `limit=1000` works. The answer was 6.2 MB, because some banners are in it as data.
- A pack has no date, also with `sort=-date`.
- `GET /api/packs/<id>/songs` gives the songs with title, artist, BPM, length and author. A chart has a name, such as `Challenge`, the number of keys, and a
  rating of its own scale, such as 24.7. That is no level of a simfile. A song says each pack that it is in.
- `download` is a zip on another host, `downloads.etternaonline.com`. It answers byte ranges. The address has raw spaces, and `%23` for `#`.
- `play_count` of the first pack by popularity was 102,777. The packs are for a keyboard, and most have the tag `4k`.
- An unknown pack gives a message as JSON.

## Players (2027-01-01)

- `GET /api/leaderboards/global` lists players with name, country and ratings, without a login.
- `GET /api/users/<name>` and `/api/users/<name>/scores` exist: for an unknown name they say that there is no such user. Not checked for a real one.
- A chart has a key of Etterna and not our hash.
