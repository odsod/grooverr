---
status: accepted
date: 2026-12-29
---

# ADR-0024: Inside or outside the folder of the game

## Context

- **Inside:** most users have a library already, in the folder of a game. The game reads it, and also
  writes in it: DeadSync puts downloads there, and changes the offset in a simfile when a player saves
  the sync ([research](../research/deadsync-songs.md#several-song-folders)).
- **Outside:** others keep the library on a server or NAS, and sync it to the game.
- Users also move from one to the other, for example when they get a second game machine.
- Two modes in the program would mean two sets of rules, tests and pages for the same features.

```
Inside                                 Outside

<folder of the game>/                  /data/
  Songs/               packs             packs/      packs    --- file sync --->  game machine
  save/profiles/       players           profiles/   players  <-- file sync -->
```

## Decision

**Both work, and Grooverr does not know which one it is.** It has independent parts, and each setup is
only another answer to the same questions. **No code asks for the setup.** A feature that needs to know
is designed wrong.

| Question                         | Answered by                                   | Grooverr                                                  |
| -------------------------------- | --------------------------------------------- | --------------------------------------------------------- |
| Where are the packs?             | Each song folder                              | Reads them, and corrects them when a user asks            |
| Where are the profiles?          | Each game                                     | Reads and edits them                                      |
| What can it write?               | A test of each folder                         | Turns off only what does not work, and says why           |
| Which folder does the game read? | The user, in the game                         | Does not know                                             |
| How do files get to the game?    | The user: the same disk, a mount or file sync | Does not know ([ADR-0006](0006-file-sync-is-external.md)) |

### Rules that make both seamless

What one setup needs holds for both. So there is no special case:

1. **Take the library as it is, where it is.** Never move, rename or import it. `packs/` is only the name
   if no setting says another.
2. **Never say "in the game".** Only the user knows what the game reads.
3. **Expect other writers.** The game, the user and a sync tool change files too. A changed simfile is read again at the next refresh.
4. **Write only for an action of a user,** and whole files only. The only thing of our own among the packs is the hidden folder
   `._grooverr`.
5. **Never open the login keys** in a profile, also if they are there.
6. **Never keep a full path.** A pack and a song are known by their folder names, a chart by its hash and
   a player by the `Guid`. So a folder can move to another disk or machine, and only the `directory` of a game or a song folder changes.

### What Grooverr writes, and where

| Step     | In the folders of the user                                                                                                                                | In its own folders         |
| -------- | --------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------- |
| Look     | Nothing                                                                                                                                                   | Database and preview cache |
| Lists    | `playlists/*.txt` and the favorites files, in the profile                                                                                                 |                            |
| Correct  | `Pack.ini` and simfiles. The originals are in `._grooverr` in the pack ([ADR-0004](0004-original-files.md))                                               |                            |
| Download | The new pack, complete. Until then in `._grooverr` in the folder, because only a move on the same disk is complete or not at all. DeadSync skips the name |                            |

- To remove Grooverr is to delete its own folders. The packs stay as they are, with their corrections. To have the published ones, restore them first.

### What the guide must explain

These differences are in the game and the host, so the user does them, once:

| The game reads              | The user                                                                              |
| --------------------------- | ------------------------------------------------------------------------------------- |
| Its own `Songs/`            | Gives this folder to Grooverr                                                         |
| Another folder              | Puts its path in `AdditionalSongFoldersReadOnly`, so that the game never writes in it |
| A folder on another machine | Syncs the packs there with a sync tool, and does the same                             |

- **With a sync in one direction, use the read-only setting.** Else a sync that a player saves in the game is written over by the next one from the
  server.
- Grooverr does not change the settings of the game.

## Alternatives considered

### Two modes, with a setting

- Texts could fit each setup better. But every feature gets two cases, a user must choose before they
  know what it means, and a mix of the two fits neither.

### Import into our layout, as Sonarr does

- One layout is less to explain. But it moves or doubles a library that already works, and there is
  no easy way back.

### A second folder, only for the game

- The projections of our first design ([ADR-0004](0004-original-files.md#alternatives-considered)).

## Consequences

- No setup needs a change in the settings of a game that reads the packs already.
- The game machine needs space for all packs, if they are synced to it.
- Players need a profile of a game that Grooverr can read. What it can do for each game is in [ADR-0057](0057-games-and-song-folders.md#other-games-than-deadsync).
- Grooverr runs on Linux or in a container ([ADR-0018](0018-deployment.md)). A library on a Windows
  machine must be shared or synced to it first.
- The system tests run the same cases on both layouts.
