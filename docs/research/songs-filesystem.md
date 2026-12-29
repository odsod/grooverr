---
date: 2026-12-28
sources:
  - https://github.com/pnn64/deadsync
  - https://github.com/pnn64/rssp
  - https://github.com/itgmania/itgmania
---

# The songs folder

What DeadSync and ITGmania accept as a songs folder, and what is really in one. Studied 2026-12-28.

- **Read:** the source of [DeadSync](deadsync.md) (`c0bff877`, with its parser `rssp`) and
  [ITGmania](itgmania.md) (`8a3bf8884acd`).
- **Tried:** the folder scan of DeadSync (`scan_song_roots`), on made-up folders.
- **Counted:** one collection of 292 published packs with 18 052 songs.
- **Not tried:** a running game.

## The tree

```
Songs/                       a root. There can be several
├── ITL Online 2024/         a pack
│   ├── Pack.ini             title, series, year, banner, sync. Optional
│   ├── banner.png           the banner of the pack
│   ├── bg.png               a file that many songs share, as `../bg.png`
│   └── Get Lucky/           a song
│       ├── Get Lucky.ssc    the simfile, or `.sm`
│       ├── Get Lucky.ogg    the music
│       └── bn.png           banner, background, jacket, video, lyrics
└── ITL/                     a folder for a series. Only DeadSync
    └── ITL Online 2023/     a pack in it
```

## What the games do

|                               | DeadSync                                    | ITGmania                                        |
| ----------------------------- | ------------------------------------------- | ----------------------------------------------- |
| `<Pack>/<Song>/`              | Yes                                         | Yes                                             |
| `<Series>/<Pack>/<Song>/`     | Yes                                         | No                                              |
| Deeper                        | Not read                                    | Not read                                        |
| Song directly in a root       | Not read                                    | Not read, with a warning                        |
| Simfiles, first one wins      | `.ssc`, `.sm`                               | `.ssc`, `.sma`, `.sm`, `.dwi`                   |
| Folder with music, no simfile | Not a song                                  | An empty song, for the editor                   |
| Sound file in the pack folder | No effect                                   | The whole pack is refused                       |
| Folder of songs beside songs  | Left out, with a message                    | Left out                                        |
| Skipped names                 | Start with `._`                             | Start with `._`, and `CVS` and `.svn`           |
| Capitals in names             | Do not count                                | Do not count                                    |
| Links to folders              | Followed                                    | Followed                                        |
| Zip files                     | Not read                                    | Packages (`.zip`, `.smzip`) are read as folders |
| Same pack in two roots        | One pack. The later root wins, song by song | One pack. The later root wins, file by file     |
| Same pack in two series       | Neither is shown                            | Does not apply                                  |
| Courses                       | `courses/**/*.crs`, at any depth            | `Courses/*.crs` and `Courses/<Group>/*.crs`     |

### Roots

- Both read their own songs folder, then `AdditionalSongFoldersReadOnly`, then `AdditionalSongFoldersWritable`. The last
  one wins. More about DeadSync: [several song folders](deadsync-songs.md#several-song-folders).
- ITGmania has such settings for courses too (`AdditionalCourseFolders...`). DeadSync does not: it reads its own `courses/`,
  and the one beside the program.

### What is a pack

- **DeadSync looks for songs, not for names.** A folder with a song in it is a pack. If it has none, but its folders
  do, it is a series. A folder with no songs at all is not shown.
- **The same pack in two series folders, or once in a series and once not, is a fault.** DeadSync then shows
  none of its songs, and writes a message in its log.
- The name of the folder is the identity of the pack, in both games.

### What is a song

- **DeadSync:** a folder with a `.ssc` or `.sm` directly in it. If there are more of one kind, it takes the first by name.
- **Music:** the file in `#MUSIC`. If it is not there, the first sound file by name, but not one that starts with `intro`.
  In `rssp`, this search finds only `.ogg`. ITGmania also finds `.mp3`, `.oga` and `.wav`.
- **Images:** those that the simfile names. If they are not there, ITGmania guesses by name (`banner`, ` bn`, `background`,
  `bg`, `cdtitle`, `jacket`), and then by size. `rssp` has a similar search, which we did not compare.
- **A path can leave the song folder,** such as `../banner.png`. Both games follow it, also with other capitals or `\`.

### Pack.ini

- Both read only the section `[Group]`, and **ignore the whole file if it has no `Version`**.
- The keys: `Version`, `DisplayTitle`, `SortTitle`, `TranslitTitle`, `Series`, `Year`, `Banner`, `Background`, `SyncOffset`.
  Only ITGmania reads `SeriesBanner`, and only DeadSync `Background`.
- With no title, the title is the name of the folder. `SyncOffset` is `NULL` or `ITG`. With anything else, the setting of the game
  counts ([9 ms sync](9ms-sync.md)).
- **The banner:** `Banner`, else the first image in the pack folder, else an image beside the pack folder with
  the name of the pack.

### What the games write

- Both can save a simfile: DeadSync the sync, ITGmania all of it in its editor. Both first
  put a copy beside it, with `.old` at the end of its name.
- DeadSync puts the packs that a player downloads in a writable root.

## What is really there

| In 292 packs                                         | Packs |
| ---------------------------------------------------- | ----- |
| No `Pack.ini`                                        | 147   |
| No image in the pack folder                          | 75    |
| Songs one level deeper, in a folder of the same name | 1     |

| In 18 052 songs                               | Songs  |
| --------------------------------------------- | ------ |
| Only `.sm`, or `.sm` with `.dwi`              | 12 595 |
| Only `.ssc`                                   | 2857   |
| `.ssc` and `.sm`                              | 2414   |
| Only `.dwi` or `.sma`, so not in DeadSync     | 186    |
| No `.ogg`, mostly `.mp3`                      | 3056   |
| No sound file                                 | 134    |
| A folder in the song folder                   | 222    |
| Letters outside ASCII in the folder name      | 190    |
| Simfile with capitals in its ending, as `.SM` | 58     |
| More than one simfile of a kind               | 5      |

- **3934 songs in 81 packs, 22% of those that DeadSync reads, use a file outside their folder:** nearly always a
  banner or background. Of these 7371 paths, 6540 lead to a file in the pack folder, 80 to one in another folder of the pack, 10 to
  one in another song, and 741 to nothing. None leaves the pack.
- 152 folders beside songs have no simfile, such as a folder of banners.
- 21 songs are in a folder of songs beside other songs, so the games leave them out. 7 simfiles are in a folder inside a song.
- One _folder_ has a name that ends in `.sm`.

## What this means for Grooverr

1. **A projection needs the shared files of a pack,** not only its songs. Without them, one song in five loses its banner or
   background ([ADR-0004](../adr/0004-original-files.md)).
2. **A projection has no folders for series.** The name goes into `Pack.ini`. Then it works in both games, and the
   fault with two series cannot happen.
3. **A folder with only a `.dwi` or `.sma` is a song with a problem.** People see that it is there, and why it is not in
   the game.
4. **A folder is not always a series.** If it has the same name as the pack in it, somebody unpacked an archive into
   one more folder.
5. Compare the names of packs and songs without regard to capitals, as the games do.
6. Look at what a file is, not only at its name. Expect names that are not ASCII.
