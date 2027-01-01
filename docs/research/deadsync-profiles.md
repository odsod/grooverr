---
date: 2026-12-28
sources:
  - https://github.com/pnn64/deadsync
---

# DeadSync: profiles

What the game keeps for each player. Studied 2026-12-28. Overview and version: [DeadSync](deadsync.md).

## Profiles

- One folder for each player in `save/profiles/`. The `Guid` under
  `[userprofile]` in `profile.ini` is the identity. The folder name is free, and
  a folder with no `Guid` is not listed.
- **Playlists:** `playlists/*.txt`. The file name is the title. Read together
  with the profile when the song screen is prepared. We found no code that
  writes them. A `playlists/` folder in the data folder holds playlists for
  everybody.
- **Favorites:** `favorites.txt` with one chart hash per line, and
  `favorited_packs.txt` and `favorited_series.txt`. Loaded with the profile and
  kept in memory. A press on the heart writes the whole file.
- **Scores:** one `.bin` file per play in `scores/local/<2 digits>/`, and an
  `index.bin`. A score has the time, rate, score, grade, judgment counts and a
  replay. The index has the best score of each chart. If it is not there, the game makes it from
  the `.bin` files when it loads the profile (`load_local_score_index_from_root`).
- **Options:** speed, noteskin and more in `profile.ini`, for each play style.
- **Login keys:** `groovestats.ini` and `arrowcloud.ini`.
- **Missing files:** when the game loads a profile, it makes those that are not there. Read in the code
  (`ensure_local_profile_files_dir`), not tried.
- **The name** is `DisplayName` in `profile.ini`. While a player is active, the game has it in memory and writes
  the whole file, so a change from outside can be lost.

## Profiles from ITGmania

- DeadSync can make a profile from one of ITGmania, with its options, scores and favorites
  (`docs/migrating-from-itgmania.md`, crate `deadsync-import`). The songs must be scanned first, because
  ITGmania stores a score under the path of the song, not under a chart hash. Not tried.

## Courses

- A course is songs played in a row, with rules such as lives. The game reads `.crs` files from
  `courses/` and has a screen for them.
- Any folder depth. An entry names a song with or without its pack, or picks one: at random, by
  most played, or by title, artist, level and more ([CRS](crs.md)).
- A course score is kept with the other scores, under `course-` and a hash of the **path** of the
  file (`course_score_hash`). So the same course on another path has other scores.
- It is XXH64 of the full path as text, with a fixed seed and the separators of the system. The path starts with the data folder of the game as it is,
  so links in it are not followed. Read in the source, commit `c0bff877`, and seen in the score of a real game on Linux. Not tried on Windows.

## Songs that share a chart

Read on 2026-12-28 in the source, commit `c0bff877`. Not tried in the game. How often it
happens: [chart hash](chart-hash.md#duplicates-in-a-real-library).

- The game does not look for duplicates. Each song shows in its own pack.
- Hearts and scores are stored by chart hash, so songs with the same chart share them
  without any work.

| Part of the game         | With several songs that have the chart                          |
| ------------------------ | --------------------------------------------------------------- |
| Hearts                   | Each of the songs is a favorite                                 |
| List of favorites        | Shows each of them. One chart with a heart is enough for a song |
| Scores and grades        | The same for each                                               |
| Recently played, popular | Shows one of them: the index has one song for each chart        |
| Playlists                | Name a folder, so one song                                      |

- A heart in the game is set for one chart, not for the whole song. A song without that
  chart gets no heart.
- Code: `SongRankingIndex` in `deadsync-score`, `build_favorites_projection_entries` in
  `deadsync-theme-simply-love`, and `runtime_toggle_favorite_for_side` in
  `deadsync-profile`.
