# DeadSync

- Repo: https://github.com/pnn64/deadsync @
  `c0bff877aee7e6b6b2252e210fab7794d239f243` (studied 2026-12-28)
- License: GPL-3.0. Stack: Rust, no crates.io packages in the workspace.
- Its simfile parser, https://github.com/pnn64/rssp, is MIT and is not on
  crates.io.
- Activity: 100 releases from 2026-04-02 to 2026-12-18. One author made most of
  the commits. The README warns that things will break.

## Song folders

- Reads `Songs/<Pack>/<Song>/`, and also `Songs/<Series>/<Pack>/<Song>/`.
- Song roots: its own `songs/`, plus `AdditionalSongFoldersReadOnly` and
  `AdditionalSongFoldersWritable` in `deadsync.ini`.
- Reads `.ssc` first, then `.sm`. It ignores `.dwi`.
- Reads `Pack.ini` in any letter case: `Version`, `DisplayTitle`, `SortTitle`,
  `TranslitTitle`, `Series`, `Year`, `Banner`, `Background`, `SyncOffset`.
- Scans at start. A player can also reload songs from the menu on the song
  screen. We found no file watching and no server that listens for requests.
- Reads the music file from disk during play, in blocks of 64 KiB for OGG. How
  far ahead it reads is not checked.
- With `FastLoad`, a normal start does not check cached songs for changes.

## Hiding songs

We searched the source for settings, scan rules and tags. There is no way to
hide a song or pack.

| Mechanism                         | Why it does not help                                |
| --------------------------------- | --------------------------------------------------- |
| Play style filter                 | Most keyboard charts are `dance-single`, as on pads |
| `#SELECTABLE:NO`                  | `rssp` reads the tag, but DeadSync does not use it  |
| Folder names that start with `._` | Skipped, but meant for macOS junk files             |
| `Series` in `Pack.ini`            | Groups packs, does not remove them                  |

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
  replay.
- **Options:** speed, noteskin and more in `profile.ini`, for each play style.
- **Login keys:** `groovestats.ini` and `arrowcloud.ini`.

## Crate reuse

Method: two small programs that use the crates by path, run read-only against a
library of about 10,000 songs on a network disk, with 16 threads.

| Test                                      | Result                          |
| ----------------------------------------- | ------------------------------- |
| Packages in the build, `deadsync-simfile` | 20, all from DeadSync or `rssp` |
| Release build                             | 8 s                             |
| Scan of the folders                       | All songs found, no failures    |
| Time, first run                           | 5.2 s scan, 22.2 s parse        |
| Time, second run                          | 3.5 s scan, 2.2 s parse         |
| Songs with no usable steps                | Fewer than 1 in 1,000           |
| Score files                               | All read, more than 100         |

- Hashes were compared with an index made by an older `rssp`. Every
  `dance-single` and `dance-double` hash was the same. Most `dance-couple`
  and `dance-routine` charts had a new hash.
- `deadsync-online` builds without the game and parses the pack catalogue. Its
  public functions use global state, its single-song download is private to the
  crate, and it needs `deadsync-gameplay` and `deadsync-input`.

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

## How it is built

Read on 2026-12-28 at commit `c0bff877`. Counts are text searches in `crates/` and `src/`,
tests included, so they are rough.

- Edition 2024, Rust 1.100 or newer. 82 crates in one flat folder, `crates/`.
- **Three layers**, by crate name: `deadlib-*` (engine), `deadsync-*` (game) and
  `deadsync-theme-*` (themes). Dependencies point down only. A test reads the output of
  Cargo and fails if a crate breaks this (`tests/layer_dependencies.rs`).
- **No packages from crates.io.** A test enforces it. The project has its own HTTP, TLS,
  JSON, zip, logging and hashing. The old packages stay in `tools/` to compare results.
- No async code. Work in the background uses threads.
- Errors are enums written by hand, or often a plain `String` (about 600 signatures).
- About 4,900 uses of `unsafe`, mostly for speed and drivers.
- About 13,600 tests. Many compare results with ITGmania ("parity").
- Lints: the `perf` group of Clippy per crate. No `rustfmt` or toolchain file.
- The workflows on GitHub build releases. None of them runs `cargo test`.
- Its rules for contributors: direct Rust, small functions, short names, `Result` for
  failures from outside, panic only for bugs, test behavior and not details.

`write_atomic` in `deadlib-platform` writes a file beside the target, syncs it and renames
it. A new file gets private permissions, so another user, such as a sync tool, cannot read
it.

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
- Code: `SongRankingIndex` in `deadsync-score`, `build_favorites_view_entries` in
  `deadsync-theme-simply-love`, and `runtime_toggle_favorite_for_side` in
  `deadsync-profile`.
