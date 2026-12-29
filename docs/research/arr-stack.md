---
date: 2026-12-28
sources:
  - https://github.com/Prowlarr/Prowlarr
  - https://github.com/Sonarr/Sonarr
---

# Arr stack

The conventions that the apps share. For one app, see its own note.

| App      | Role                      | Note                       |
| -------- | ------------------------- | -------------------------- |
| Prowlarr | Manages indexers          | [prowlarr.md](prowlarr.md) |
| Sonarr   | Series: search and import | [sonarr.md](sonarr.md)     |
| Radarr   | Films                     | Not studied                |
| Lidarr   | Music                     | Not studied                |
| Seerr    | Requests and approval     | [seerr.md](seerr.md)       |
| Jellyfin | Watch and listen          | [jellyfin.md](jellyfin.md) |

## Shared by Prowlarr and Sonarr

Studied 2026-12-28 in the source of both apps, at the commits in their notes.

- **One provider pattern.** Indexers, download clients and notifications share
  one interface: name, settings, status message and `Test()`. The API describes
  the settings as `fields`, so one form in the web page serves every provider.
- **API key** in the `X-Api-Key` header or the `apikey` query parameter.
- **Slow work is a command:** `POST /command`, then read its state.
- **Shared resources:** `/indexer`, `/downloadclient`, `/notification`,
  `/history`, `/health`, `/command`, `/tag`, `/system`.
- **OpenAPI:** both have an `openapi.json` in the repo.
- **Secrets:** the API returns `********` in place of a saved secret.
- **Pace:** 2 s between requests to an indexer by default.
- **Failure:** a provider that fails is paused, from 1 minute up to 24 hours.
  `Retry-After` is obeyed.
- **`robots.txt`:** no code reads the `robots.txt` of a site.
- **License:** GPL-3.0.

## Docker guide of the Servarr wiki

Read 2026-12-28 in part: https://wiki.servarr.com/docker-guide

- One user per app, one shared group, and umask 002. Then each app can read and write the
  files of the others. One shared user with umask 022 is the simple way.
- One mount for all media, so that hardlinks and instant moves work.
- The same paths in every container.
