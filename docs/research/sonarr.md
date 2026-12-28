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
