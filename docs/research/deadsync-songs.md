---
date: 2026-12-28
sources:
  - https://github.com/pnn64/deadsync
---

# DeadSync: songs

How the game finds, reads and shows songs. Studied 2026-12-28. Overview and version: [DeadSync](deadsync.md).

## Song folders

All about the folders, for both games: [the songs folder](songs-filesystem.md).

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

## Several song folders

Read in the source, commit `c0bff877`. The first three points are also tried with
`scan_song_roots` and `merge_pack_scans`, on made-up folders.

- **Packs with the same name become one.** If two folders have the same pack and song, the later
  folder wins, for that song only. Its `Pack.ini` wins too. The order is: the game's own `songs/`, the
  one beside the program, then the additional ones.
- If the game's own `songs/` is not there, the others are still read.
- A folder whose name starts with `._` is skipped. One that starts with only `.` is read as a pack.
- The game's own `songs/` is always read. No setting turns it off or gives it another path.
- **The game writes in simfiles.** When a player saves a change of the sync, it writes the offset
  into the file in place (`save_song_offset_delta_to_simfile`), not in a new file. It skips folders in
  `AdditionalSongFoldersReadOnly`.
- The settings are in `deadsync.ini`, not on a screen of the game.

## Series

Read in the source, commit `c0bff877`, in `scan.rs` and `select_music.rs`. Not tried in the game.

- **A series is a row in the song list,** with a banner and the number of its songs. Its packs open below it. A player
  can give it a heart (`favorited_series.txt`).
- **Its name comes from one of two places.** The setting `SelectMusicSeriesSource` says which: `Series` in `Pack.ini`,
  which is the default, or the folder that the pack is in.
- **A pack can be one folder deeper:** `Songs/<Series>/<Pack>/<Song>`. If a folder has songs of its own, it is a pack, and
  folders of songs in it are left out.
- The name of the pack folder is still the key of the pack. If the same pack is in two different series folders, the
  game shows neither.
- Series are sorted by name, between the packs that have none.
- The banner is that of the first pack. ITGmania first takes `SeriesBanner` from a `Pack.ini` of the series.

## Hiding songs

We searched the source for settings, scan rules and tags. There is no way to
hide a song or pack.

| Mechanism                         | Why it does not help                                |
| --------------------------------- | --------------------------------------------------- |
| Play style filter                 | Most keyboard charts are `dance-single`, as on pads |
| `#SELECTABLE:NO`                  | `rssp` reads the tag, but DeadSync does not use it  |
| Folder names that start with `._` | Skipped, but meant for macOS junk files             |
| `Series` in `Pack.ini`            | Groups packs, does not remove them                  |

## Several simfiles in a folder

Tested on 2026-12-28 with `scan_songs_dir` of `rssp`, and two folders from a library of 10,707 songs.

- It takes the first `.ssc` by name, and `(` comes before `.`. So `Song(1).ssc` wins over `Song.ssc`.
- It does not look at another file if the first one has no steps: `analyze` then fails with "No matching steps".
- In that library, 8713 folders had one simfile, 1992 one `.ssc` and one `.sm`, and 2 had several of a kind.
