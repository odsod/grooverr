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

## Lists, songs and links (2026-12-29)

- 2,103 packs. `/pack_search/` shows 50 for each page, so 43 pages. `order_by=upload_date` with `order_dir=desc` gives the newest first.
- A row of the list has the name, the date and the number of songs, but no link. Some packs have only a year, such as `2012`.
- The page of a pack has each song with title, subtitle, artist, length, BPM, and a level for each difficulty of singles and doubles.
- A pack can have no link, or two. The links of a sample of 31 packs:

| Link                         | Packs |
| ---------------------------- | ----- |
| A pack page, StepManiaOnline | 13    |
| A file on Google Drive       | 7     |
| Dropbox                      | 3     |
| A folder on Google Drive     | 1     |
| Mega                         | 1     |
| None, or another host        | 6     |

- One of the files on Google Drive was a `.rar`.
- MediaFire gives a web page and not a file.
- An unknown pack gives the status 404.
