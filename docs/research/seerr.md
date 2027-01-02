---
date: 2026-12-28
sources:
  - https://github.com/seerr-team/seerr
  - https://docs.seerr.dev/extending-seerr/reverse-proxy
---

# Seerr

- Repo: https://github.com/seerr-team/seerr @
  `3592e19ea1b66d6242cadc8773ae711838b9fac5` (studied 2026-12-28 by reading the
  source; the app was not run). License: MIT.
- People browse films and series and request them. Someone with the right approves,
  and Seerr sends the request to Radarr or Sonarr.
- Conventions of the other apps: [arr stack](arr-stack.md).

## Requests

- **Two states, kept apart.** The request is `PENDING`, `APPROVED`, `DECLINED`,
  `FAILED` or `COMPLETED`. The media is `UNKNOWN`, `PENDING`, `PROCESSING`,
  `PARTIALLY_AVAILABLE`, `AVAILABLE`, `BLOCKLISTED` or `DELETED`.
- **Approval is a permission.** A request from a user with `AUTO_APPROVE` or
  `MANAGE_REQUESTS` is approved when it is made. All others wait. The same call
  serves both cases.
- **Duplicates are refused:** a second request for a film is an error while the
  first is not declined or completed.
- A declined film can be requested again. Only the **blocklist** stops that: it
  holds a title for everybody, with the user who added it.
- A request has no field for a reason, neither from the person who asks nor from the
  person who declines. Comments exist only on **issues**, which report a problem
  with media.
- Optional quotas: a number of requests for each user in a number of days.

## Users and API

- Permissions are bits on the user, such as `REQUEST`, `AUTO_APPROVE`,
  `MANAGE_REQUESTS` and `MANAGE_BLOCKLIST`.
- **One API key for the whole server.** It acts as the first administrator. The
  header `X-API-User` makes it act as another user.
- Web users have a session cookie. Login is local or through Jellyfin, Plex or Emby.
- Main calls: `POST /request`, `GET /request`, `POST /request/{id}/{status}`,
  `POST /request/{id}/retry`, `/blocklist`, `/watchlist`, `/issue`.

## Notifications

- Events: pending, approved, declined, available, failed, auto-approved and the
  events of issues.
- Sent by e-mail, web push, webhook, ntfy, Gotify, Discord, Slack and others.

## Deployment

- The image runs as the user `node` (ID 1000), never as root. The guide says to give the
  config folder to that user first.
- The container needs `init: true`, because the image has no init process.
- **No built-in backup.** The guide says what to copy: use a snapshot of the disk, stop the
  app first, or use `.backup` of SQLite.
- The guide also has a systemd unit, with settings in `/etc/seerr/seerr.conf`.

## Below a path of another site

Read on 2027-01-02: [the documentation](https://docs.seerr.dev/extending-seerr/reverse-proxy), and the issues.

- Not supported: "only subdomain configurations are supported". For nginx there is a way that replaces text in each answer, "not officially supported".
- [The issue in Overseerr](https://github.com/sct/overseerr/issues/274), from which Seerr comes, has 98 votes and was still open.
- [A pull request](https://github.com/seerr-team/seerr/pull/3405) with more than 600 lines was closed in August 2026, without a merge, because of how it was made.
