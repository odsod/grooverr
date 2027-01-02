---
date: 2027-01-02
sources:
  - https://www.itgmania.com
  - https://github.com/itgmania/itgmania
  - https://github.com/stepmania/stepmania
---

# ITGmania

- Site: https://www.itgmania.com. The dance game that DeadSync is compatible with. A fork of
  StepMania.
- Read 2026-12-28 in the [source](https://github.com/itgmania/itgmania), commit `8a3bf88`.
  Not tried in the game.

## What it models

| Thing   | Is                                                                             |
| ------- | ------------------------------------------------------------------------------ |
| Group   | A pack: title, sort title, translit title, series, year, banner, sync, version |
| Song    | A folder. Its identity is the path                                             |
| Steps   | A chart. Has a GrooveStats hash with a version                                 |
| Course  | Songs played in a row, with rules such as lives, in a `.crs` file              |
| Trail   | The charts of a course at one difficulty                                       |
| Profile | A player: options, totals, goals for calories and time, scores, screenshots    |

- Scores belong to song path and chart, so they do not follow a song to another pack.
- `Profile` and `SongManager` have no favorites and no playlists. There is a list of
  preferred songs.
- Title, subtitle and artist each have a second field in Latin letters (`Translit`).

## Song folders

- `AdditionalSongFoldersReadOnly` and `AdditionalSongFoldersWritable` are settings here too. Each folder
  is mounted at `/Songs`, together with the game's own (`src/StepMania.cpp`).
- The one that is mounted last wins, file by file: the writable ones, then the read-only ones, then the game's own.
- All about the folders, for both games: [the songs folder](songs-filesystem.md).

## Sync

- How the sync is set and changed: [ITGmania: sync](itgmania-sync.md).

## StepMania

- [StepMania](https://github.com/stepmania/stepmania), commit `7cbaff8`, has the same model
  of songs, courses and profiles. It has no `Group` with title, series and sync.

## Profiles

The files of a player, and how those of StepMania and Project OutFox differ: [profiles of other games](itgmania-profiles.md).
