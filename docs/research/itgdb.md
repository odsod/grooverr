---
date: 2026-12-28
sources:
  - https://itgdb.net
---

# ITGdb

- Site: https://itgdb.net (checked 2026-12-28 with a search page and one pack
  page)
- A database of packs, songs and charts.

## Access

- HTML pages. We did not look for an API.
- `/pack_search/` takes `search_by`, `order_by`, `order_dir`, `category` and
  `page`. `/song_search/` also exists.
- `/packs/<id>/` has authors, release date, category, and each song with
  artist, length, BPM and difficulties.
- The download link goes to another site. The one pack opened links to Mega.
- There is no `robots.txt`.
