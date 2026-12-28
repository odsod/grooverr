# DeadSync: songs

How the game finds, reads and shows songs. Studied 2026-12-28. Overview and version: [DeadSync](deadsync.md).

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
