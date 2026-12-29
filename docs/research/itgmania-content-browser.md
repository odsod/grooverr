---
date: 2026-12-28
sources:
  - https://github.com/GRosewood/itgmania-content-browser
---

# ITGmania Content Browser

- Repo: https://github.com/GRosewood/itgmania-content-browser @
  `8ad24991ca88194b2ab48fe28681b15912366341` (studied 2026-12-28 by reading its
  README and code)
- Adds pack search and download to ITGmania. DeadSync has the same feature built
  in ([DeadSync](deadsync-content-browser.md#discovery-in-the-game)). License: GPL-3.0.

## Single songs

- A player can take one song instead of the whole pack.
- The song goes into the group `Content Browser Singles - ITG Sync` or
  `Content Browser Singles - NULL Sync`, by the sync of its pack.
- The reason for two groups: `Pack.ini` sets the sync for a whole group, so songs
  with different sync must not share one.
