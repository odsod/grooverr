---
date: 2026-12-30
sources:
  - https://github.com/pnn64/deadsync
  - https://github.com/itgmania/itgmania
  - https://etternaonline.com
---

# Archives of packs and songs

Studied 2026-12-30: in which formats packs and songs are published, and how the files lie in them.

## Method

- For 480 random packs of Etterna Online, we read only the list of files at the end of each zip. They come from a list of 504 packs, out of 17 random pages of its API.
- 18 archives of StepManiaOnline, Etterna Online, Simfile Archive and a web folder were looked at one by one.
- `__MACOSX/`, `Thumbs.db`, `desktop.ini` and names that begin with a dot were not counted.
- Not a random sample of all sites: StepManiaOnline counts each read as a download, so we read few there. Rare layouts can be missing.

## Formats

| Format   | Where                                                   | What it is                                                                      |
| -------- | ------------------------------------------------------- | ------------------------------------------------------------------------------- |
| `.zip`   | All sites                                               | Only "stored" and "deflate" in all that we listed. None had a password or ZIP64 |
| `.smzip` | Simfile Archive, old packs                              | A zip for the root folder of StepMania, so it begins with `Songs/`              |
| `.rar`   | 3 of 8 packs of Simfile Archive, 1 of 31 links of ITGdb | Another format. No part of it can be read alone                                 |
| `.7z`    | Not seen                                                |                                                                                 |

- An `.smzip` can also have themes and other parts of the game, and a `smzip.ctl`, which describes the package. ITGmania leaves `.ctl` files out when it installs one.

## Layouts

| Layout                                        | Etterna Online, of 480 | Also seen on                                             |
| --------------------------------------------- | ---------------------- | -------------------------------------------------------- |
| `Pack/Song/`                                  | 444                    | StepManiaOnline, Simfile Archive, web folder             |
| `Pack/Song/`, and simfiles in deeper folders  | 35                     | Web folder                                               |
| No simfile                                    | 1                      |                                                          |
| `Song/`, with no pack folder                  | 0                      | Zenius-I-vanisher, for packs and single songs            |
| `Songs/Pack/Song/`                            | 0                      | Simfile Archive: an `.smzip`, with `smzip.ctl` beside it |
| `Pack/Song/`, and a loose file beside `Pack/` | 0                      | Simfile Archive: a readme                                |
| Two packs in one archive                      | 0                      | Simfile Archive                                          |

- Files and folders without a simfile in `Pack/` are common: banners, texts, courses.

### Simfiles in deeper folders

- In 27 of the 35, all of them are inside the folder of a song: old copies of an editor (`FileBackup/`), drafts, or another version.
- In 8, some are in a folder that is no song itself, such as `Extras/`. In one pack these are 64 songs, beside 142 at the usual place.
- **DeadSync and ITGmania read no simfile there** ([research](songs-filesystem.md)). So a player who unpacks such a pack by hand does not see them either.

## How the games unpack

- **ITGmania** copies all files of a package but `.ctl` into its root folder, or reads a `.zip` or `.smzip` in `Packages/` as if it were unpacked there. It reads only
  "stored" and "deflate", and leaves out files with a password.
- **DeadSync** writes all files of a downloaded zip into the folder of its songs, and leaves out paths that lead outside. It does not look for songs in it.
- Neither has a rule for the layout. A wrong one is only seen as a pack that is not there.

## What follows

- One rule finds the songs in 479 of the 480: they are the folders with a simfile that are nearest to the top.
- To refuse deeper simfiles loses 7 of 100 of these packs.
