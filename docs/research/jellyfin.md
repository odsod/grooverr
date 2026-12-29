---
date: 2026-12-28
sources:
  - https://github.com/jellyfin/jellyfin
  - https://github.com/jellyfin/jellyfin-packaging
---

# Jellyfin

- Repos: https://github.com/jellyfin/jellyfin @ `8d9b2e8f` and
  https://github.com/jellyfin/jellyfin-packaging @ `12a5fb71` (studied 2026-12-28 by
  reading the source; the app was not run). License: GPL-2.0.
- Only deployment was studied. Users and libraries were not.

## Container

- Its own image on Debian slim, for several processor types.
- Mounts: `/config` and `/cache`. Media is mounted where the user likes.
- No user is set in the image. The two folders have mode 777, so that any user can be
  chosen from outside.
- Health check: `curl` on `/health`, every 30 s. The address needs no login.

## systemd

- The Debian package has a unit with its own user, `Restart=on-failure`, and settings from
  `/etc/default/jellyfin`.

## Upgrades

- The server updates its own database at start.
- A migration can ask for a copy of the database first. If it fails, the copy is put back
  and the error is logged. The copy is deleted after success.
- An existing server refuses to start with an empty database. The message says what to do.

## Backup

- The server can make and restore a backup of itself through the API.
