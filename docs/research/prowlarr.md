---
date: 2026-12-28
sources:
  - https://github.com/Prowlarr/Prowlarr
  - https://github.com/Prowlarr/Indexers
---

# Prowlarr

- Repos, studied 2026-12-28 by reading the source. The app was not run.
  - https://github.com/Prowlarr/Prowlarr @ `0317c7b22fd784744c7663fdbaaa629a0cd316d3`
  - https://github.com/Prowlarr/Indexers @ `3672a5a3f0536404e7346878cb7a982fe5be3964`
- Conventions that it shares with other apps: [arr stack](arr-stack.md).

## Indexers

- **Declared capabilities.** An indexer says what it supports, such as RSS,
  search and pages, and which search terms and categories it knows.
- **Code or data.** Some indexers are classes. Most are YAML files that one
  engine reads: 581 files in `definitions/v11`. They update apart from the app.
- **One result type.** Every indexer returns the same release: `guid`, `title`,
  `size`, `indexerId`, `downloadUrl`, `infoUrl`, `publishDate`.
- **Search and grab.** `GET /search` keeps its results in a cache for 30 minutes.
  `POST /search` with `guid` and `indexerId` grabs one.

## Access and load

- **Browser cookie:** a user can paste one. 139 of the 581 definitions log in
  this way.
- **User agent:** the default is the app's name and version. 17 of the cookie
  definitions ask for the browser's.
- **Cloudflare:** it detects the protection and says that FlareSolverr may be
  required. That is a separate, optional app.
- **Pace:** 77 definitions set their own delay.
- **Limits:** optional query and grab limits, per hour or day.
