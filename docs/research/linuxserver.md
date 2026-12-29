---
date: 2026-12-28
sources:
  - https://www.linuxserver.io
  - https://github.com/linuxserver/docker-sonarr
---

# LinuxServer.io images

- Site: https://www.linuxserver.io. Many people run the arr apps from its images.
- Read 2026-12-28: the README and the Dockerfile of
  https://github.com/linuxserver/docker-sonarr. Nothing was run.

## Conventions

- One `/config` mount for the database and settings of the app.
- `PUID` and `PGID` set the user and group, `UMASK` the file permissions, and `TZ` the time
  zone. The container starts as root and then changes to that user.
- `--user` and a read-only file system work too, for this image.
- `FILE__<NAME>` reads a setting from a file, for secrets.
- The README warns that separate mounts for media and downloads prevent hardlinks.
