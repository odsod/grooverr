# Discovery in Prowlarr and Sonarr

- Studied 2026-12-28, by reading the source:
  - https://github.com/Prowlarr/Prowlarr @ `0317c7b22fd784744c7663fdbaaa629a0cd316d3`
  - https://github.com/Prowlarr/Indexers @ `3672a5a3f0536404e7346878cb7a982fe5be3964`
  - https://github.com/Sonarr/Sonarr @ `f8e9c8e6c363f4d8a225332f772afcff858f1109`
- The apps were not run. Seerr, Jellyfin and Lidarr were not studied.

## Sources (indexers)

- **One provider pattern.** Indexers, download clients, import lists and
  notifications share one interface: name, settings, status message and `Test()`.
  The API describes the settings as `fields`, so one form in the web page serves
  every provider.
- **Declared capabilities.** An indexer says what it supports, such as RSS,
  search and pages, and which search terms and categories it knows.
- **Code or data.** Some indexers are classes. Most are YAML files that one
  engine reads: 581 files in `definitions/v11`. They update apart from the app.
- **One result type.** Every indexer returns the same release: `guid`, `title`,
  `size`, `indexerId`, `downloadUrl`, `infoUrl`, `publishDate`.

## Access and load

| Topic          | What Prowlarr does                                                                      |
| -------------- | --------------------------------------------------------------------------------------- |
| `robots.txt`   | No code reads the `robots.txt` of a site. The only hits serve the app's own file        |
| Browser cookie | A user can paste one. 139 of the 581 definitions log in this way                        |
| User agent     | Default is the app name and version. 17 cookie definitions ask for the browser's        |
| Cloudflare     | Detects it and says that FlareSolverr may be required. That is a separate, optional app |
| Pace           | 2 s between requests by default. 77 definitions set their own delay                     |
| Limits         | Optional query and grab limits, per hour or day                                         |
| Failure        | Waits longer each time, from 1 minute to 24 hours. Obeys `Retry-After`                  |
| Secrets        | The API returns `********` in place of a saved secret                                   |

## From search to library

1. **Search:** `GET /release` in Sonarr, `GET /search` in Prowlarr. Results stay
   in a cache for 30 minutes.
2. **Decide:** Sonarr runs a list of small rules on each release, such as size,
   free space and blocklist. A rejected release still shows, with the reasons.
3. **Grab:** `POST` the `guid` and `indexerId` of a result.
4. **Download:** an external client does it. Sonarr follows it in a queue.
5. **Import:** a second list of rules checks the files, then Sonarr makes
   hardlinks, or copies where it cannot.
6. **Problem:** the item stays in the queue as `ImportBlocked` with a reason,
   and a person can do a manual import.
7. **Failed download:** goes on the blocklist. By default, Sonarr looks for
   another release.

- Download states: `Downloading`, `ImportPending`, `Importing`, `Imported`,
  `ImportBlocked`, `FailedPending`, `Failed`, `Ignored`.
- A blackhole client watches a folder for finished downloads.
- Import lists add wanted items from other services. An exclusion list keeps
  removed items from coming back.

## API

- The key goes in the `X-Api-Key` header or the `apikey` query parameter.
- Slow work is a command: `POST /command`, then read its state.
- Common resources: `/indexer`, `/release`, `/queue`, `/history`, `/blocklist`,
  `/importlist`, `/rootfolder`, `/health`, `/command`, `/manualimport`.
- Both apps publish an OpenAPI file.
