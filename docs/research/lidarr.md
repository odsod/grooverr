---
date: 2026-12-28
sources:
  - https://lidarr.audio
  - https://github.com/Lidarr/Lidarr
---

# Lidarr

- Site: https://lidarr.audio. The music manager of the arr stack.
- Read 2026-12-28 in the [source](https://github.com/Lidarr/Lidarr), commit `f602526`.

## What it models

- Artist, album, release and track. A release is one edition of an album, so different
  editions of the same music have one parent.
- Artists and albums have a date added, and can be monitored: new releases are fetched.
- An artist has tags, a quality profile and a metadata profile.
- IDs come from an online catalogue, and old IDs are kept when it merges entries.
