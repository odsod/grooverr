---
status: accepted
date: 2026-12-28
---

# ADR-0006: File sync is external

## Context

- The server and the game often run on different machines. The game needs songs
  and playlists, and the server needs scores and favorites.
- Good tools for this exist already, and users have their own preferences.
- DeadSync reads music from disk during play, so a slow read can stop the music.

## Decision

Grooverr relies on external syncing tools, such as Syncthing. It has no sync
code, no agent on the game machine and no settings for a specific tool. The
interface is normal folders.

### Who is responsible for what

| Part          | Responsible for                                                                    |
| ------------- | ---------------------------------------------------------------------------------- |
| **Grooverr**  | Correct and complete files in its folders. Repair of lost edits in `favorites.txt` |
| **Sync tool** | Transport, retries, conflicts, versions of old files, and security in transit      |
| **Game**      | Scores, options and favorites in the profile. Loads new files at start or reload   |
| **User**      | Choose the tool, connect the folders, and leave out the login keys                 |

### What the user connects

| Folder               | Direction       | Leave out                           |
| -------------------- | --------------- | ----------------------------------- |
| The packs (`packs/`) | Server to game  | `._grooverr`, if you like           |
| DeadSync profiles    | Both directions | `groovestats.ini`, `arrowcloud.ini` |

- The game reads the packs as an extra, read-only song folder
  (`AdditionalSongFoldersReadOnly` in DeadSync). Songs that a player installs in the
  game itself go to the game's own folder, and are not in Grooverr.

### What Grooverr guarantees to any tool

- **One writer for each file**, except `favorites.txt`
  ([ADR-0005](0005-player-data.md)). This makes sync in both directions safe.
- **Whole files only.** Grooverr writes a new file and renames it into place, so
  a tool never sees half a file.
- **Any order.** Files can arrive late and in any order.
- **No sync needed.** If the server and the game share a disk or a mount, the
  same folders work directly.

### Conflict copies

- A sync tool keeps both versions if two sides changed a file, and gives one another name. Grooverr says so, because else nobody sees
  what is missing ([ADR-0005](0005-player-data.md#conflict-copies)).
- **Only the exact names of Syncthing count:** `<name>.sync-conflict-<date>-<time>-<device>.<ext>`. A looser rule hides a playlist that a
  person named so. Another tool is one more pattern, when somebody needs it.
- This is the one thing that Grooverr knows about a tool. It needs no setting.

## Alternatives considered

### Our own sync agent

- One more program to build, install and update on each operating system, for a
  job that other tools do well.

### Require a network mount

- The game stops when the network or the server is down, and each read pays the
  network delay. A mount stays possible for users who accept that.
- It does not prevent lost edits, because the game keeps favorites in memory.

### Control a sync tool through its API

- It ties Grooverr to one tool and its versions.

## Consequences

- Setup has one more step, and the documentation must explain it with an
  example.
- Grooverr cannot see if a sync is late or broken.
