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
