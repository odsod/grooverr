---
date: 2026-12-28
sources:
  - https://github.com/pnn64/deadsync
---

# DeadSync: content browser

How a player gets songs in the game. Studied 2026-12-28. Overview and version: [DeadSync](deadsync.md).

## Discovery in the game

- "Find Content" browses StepManiaOnline, previews charts, and installs packs
  and single songs.
- "Rip Packs" deals fifteen random songs from many packs. It leaves out keyboard
  packs, see [StepManiaOnline](stepmaniaonline.md#keyboard-packs).

### Single songs

From `docs/content-browser.md` and `smo_songs.rs`:

- One song goes into the group `Content Browser Singles - NULL Sync`, whatever
  pack it came from.
- `SyncOffset` in `Pack.ini` applies to a whole group. DeadSync therefore edits
  the offset of a song from an ITG-synced pack by 9 ms when it installs it.
- A "Rip Packs" set becomes a new pack, `Content Booster Pack <n>`. Its `Pack.ini`
  lists where each song came from.
