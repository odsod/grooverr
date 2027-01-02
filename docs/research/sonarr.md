---
date: 2026-12-28
sources:
  - https://github.com/Sonarr/Sonarr
  - https://wiki.servarr.com/sonarr/settings
---

# Sonarr

- Repo: https://github.com/Sonarr/Sonarr @
  `f8e9c8e6c363f4d8a225332f772afcff858f1109` (studied 2026-12-28 by reading the
  source; the app was not run)
- Conventions that it shares with other apps: [arr stack](arr-stack.md).

## From search to library

1. **Search:** `GET /release`. Results stay in a cache for 30 minutes.
2. **Decide:** a list of small rules checks each release, such as size, free
   space and blocklist. A rejected release still shows, with the reasons.
3. **Grab:** `POST /release` with the `guid` and `indexerId` of a result.
4. **Download:** an external client does it. Sonarr follows it in `/queue`. A
   blackhole client watches a folder for finished downloads.
5. **Import:** a second list of rules checks the files. Then Sonarr makes
   hardlinks, or copies where it cannot.
6. **Problem:** the item stays in the queue as `ImportBlocked` with a reason, and
   a person can do a manual import.
7. **Failed download:** goes on the blocklist. By default, Sonarr looks for
   another release.

Download states: `Downloading`, `ImportPending`, `Importing`, `Imported`,
`ImportBlocked`, `FailedPending`, `Failed`, `Ignored`.

## Import lists

- Add wanted items from other services.
- An exclusion list keeps removed items from coming back.

## Deployment

Read 2026-12-28 at commit `f8e9c8e6`.

- `GET /ping` needs no login. It reads the settings from the database and answers `OK` or
  an error 500. `/health` in the API is a list of problems with advice, such as a missing
  root folder.
- Settings are in a file, and environment variables such as `SONARR__AUTH__RESETTOKEN`
  replace them.
- Backup: a zip of the database and settings every 7 days, kept for 28 days. It is also
  made before Sonarr updates itself.
- The systemd unit in the Debian package: its own user, `UMask=002`, and
  `Restart=on-failure`.

## Below a path of another site

Read on 2027-01-02: [the settings](https://wiki.servarr.com/sonarr/settings), and the source at commit `47a64489`.

- The setting is "URL Base", such as `/sonarr`. It is empty by default.
- The server answers below the path, and sends a request without it there (`UrlBaseMiddleware.cs`). The proxy does not cut the path off.
- The page is built once for all paths: when the server sends the HTML, it writes the path into it (`HtmlMapperBase.cs`, `__URL_BASE__`).
