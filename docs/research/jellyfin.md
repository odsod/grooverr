---
date: 2026-12-28
sources:
  - https://github.com/jellyfin/jellyfin
  - https://github.com/jellyfin/jellyfin-packaging
  - https://jellyfin.org/docs/general/post-install/networking/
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

## A forgotten password

Read on 2027-01-01 at `208076ef`: `DefaultPasswordResetProvider.cs`, `UserManager.cs` and `UserController.cs`, and the
[troubleshooting page](https://jellyfin.org/docs/general/administration/troubleshooting/). The app was not run.

- Two calls need no login: `ForgotPassword` with a name, and `ForgotPassword/Pin`.
- For a request from the local network, the server writes a file `passwordreset<hash of the name>.json` into its data folder, with a PIN of 32 random
  bits that ends after 30 minutes. The answer has the path of the file, also if there is no such user.
- The PIN becomes the password of the user.
- We found no limit for guesses in these files, and nothing in this path that ends the logins. A new password in the page does end the others.
- If that does not work, the documentation says how to unlock a user with SQL in the database.

## Below a path of another site

Read on 2027-01-02: [the documentation](https://jellyfin.org/docs/general/post-install/networking/), and the source at commit `208076ef`.

- The setting is "Base URL", such as `/jellyfin`. It is empty by default.
- The server itself answers below the path, and sends a request without it there (`BaseUrlRedirectionMiddleware.cs`). The proxy does not cut the path off.
- The documentation says that it breaks HDHomeRun, DLNA, Sonarr, Radarr and MrMC, and that most clients need the path in their address.
- There are issues about it for each of some versions, such as [#15597](https://github.com/jellyfin/jellyfin/issues/15597) and [#16291](https://github.com/jellyfin/jellyfin/issues/16291), which was open.
