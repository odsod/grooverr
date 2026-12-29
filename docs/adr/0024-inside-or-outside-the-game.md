# ADR-0024: Inside or outside the folder of the game

## Status

Proposed

## Date

2026-12-28

## Context

- **Inside:** most users have a library already, in the folder of a game. The game reads it, and also
  writes in it: DeadSync puts downloads there, and changes the offset in a simfile when a player saves
  the sync ([research](../research/deadsync-songs.md#several-song-folders)).
- **Outside:** others keep the library on a server or NAS, and sync a part of it to the game.
- Users also move from one to the other, for example when they get a second game machine.
- Two modes in the program would mean two sets of rules, tests and pages for the same features.

```
Inside                                 Outside

<folder of the game>/                  /data/
  Songs/               originals         packs/               originals
  projections/arcade/  a projection      projections/arcade/  a projection  --- file sync --->  game machine
  save/profiles/       players           profiles/            players      <-- file sync -->
```

## Decision

**Both work, and grooverr does not know which one it is.** It has independent parts, and each setup is
only another answer to the same questions. **No code asks for the setup.** A feature that needs to know
is designed wrong.

| Question                         | Answered by                                   | Grooverr                                                  |
| -------------------------------- | --------------------------------------------- | --------------------------------------------------------- |
| Where are the originals?         | Libraries: one or more, as resources          | Reads them                                                |
| Where do projections go?         | A setting: one folder, for all projections    | Makes a projection when a user asks                       |
| Where are the profiles?          | A setting: one folder                         | Reads and edits them                                      |
| What can it write and link?      | A test of each folder                         | Turns off only what does not work, and says why           |
| Which folder does the game read? | The user, in the game                         | Does not know                                             |
| How do files get to the game?    | The user: the same disk, a mount or file sync | Does not know ([ADR-0006](0006-file-sync-is-external.md)) |

### Rules that make both seamless

What one setup needs holds for both. So there is no special case:

1. **Take the library as it is, where it is.** Never move, rename or import it. `packs/` is only the name
   in a new library.
2. **A projection is optional.** With the filter `true` and no sync, it has all songs as they are. So a game that
   changes over to it looks the same.
3. **Say "in the projection `arcade`", never "in the game".** Only the user knows what the game reads.
4. **Expect other writers.** "Never edited" is a promise about grooverr, not about the game or the user.
   A changed simfile is read again at the next refresh, and its corrected copy in a projection is made again.
5. **Write only for an action of a user,** and whole files only. No marks or files of our own beside
   the songs.
6. **Never open the login keys** in a profile, also if they are there.
7. **Never keep a full path.** A pack and a song are known by their folder names, a chart by its hash and
   a player by the `Guid`. So a library can move to another disk or machine, and only the root
   folders and settings change. A library is the one place that has a full path.

### What grooverr writes, and where

| Step             | In the folders of the user                                                                                 | In its own folders                                                     |
| ---------------- | ---------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------- |
| Look             | Nothing                                                                                                    | Database and preview cache                                             |
| Lists            | `playlists/*.txt` and the favorites files, in the profile                                                  |                                                                        |
| Choose the songs | Nothing                                                                                                    | A projection: hardlinks, a `Pack.ini` per pack, and corrected simfiles |
| Download         | The new pack, complete. Until then in a hidden folder there, `._grooverr`. Only if the library is writable |                                                                        |

- The hidden folder is in the library, because only a move on the same disk is complete or not at all. DeadSync skips names
  that start with `._`.
- To remove grooverr is to delete its own folders.
- `projections/` is beside the originals, never in them: a game would read it as packs.

### What the guide must explain

These differences are in the game and the host, so the user does them, once:

| The game reads the originals from | To use a projection, the user                                                                    |
| --------------------------------- | ------------------------------------------------------------------------------------------------ |
| Its own `Songs/`                  | Renames that folder and adds the projection. DeadSync always reads its own one                   |
| An additional folder              | Puts the path of the projection in its place                                                     |
| Nowhere yet                       | Adds the projection, and connects it with file sync or a mount if the game is on another machine |

- The projection goes in `AdditionalSongFoldersReadOnly`. **Never in the writable setting:** the game writes
  in place, and a hardlink would carry that into the original.
- The own folder of the game can be a second folder of originals. Then packs that a player gets inside
  the game show in grooverr too. The game always shows them.
- Grooverr does not change the settings of the game.

## Alternatives considered

### Two modes, with a setting

- Texts could fit each setup better. But every feature gets two cases, a user must choose before they
  know what it means, and a mix of the two fits neither.

### Import into our layout, as Sonarr does

- One layout is less to explain. But it moves or doubles a library that already works, and there is
  no easy way back.

### The game's folder is the projection, and the originals move away

- No setting in the game to change. But the folder that the user knows becomes ours, and a mistake
  hits the only copy.

### A projection with only the corrected songs, beside the originals

- In DeadSync, a song in an additional folder replaces the same song in the game's own folder. So
  the sync can be corrected with no rename.
- A user can do this now, with the filter `sync == "ITG_SYNC"`. But nothing can be hidden this way, so the
  guide does not start here.

### Hide a song by a change to its original

- For example, another file name for the simfile. It needs no projection, but edits originals.

## Consequences

- To hide a song costs a user with a library inside the game one change in the game. All before that
  costs none.
- Hardlinks need the originals and `projections/` on one filesystem **and** in one mount. Linux also lets
  a program link only files that it owns or can write. A library that is connected as read-only must
  be connected in another way before the first projection.
- After the change to a projection, a pack that is copied in by hand is in it after the next refresh, if the filter
  finds it.
- Players need a DeadSync profile. With only ITGmania, grooverr shows no hearts, lists or scores.
- Grooverr runs on Linux or in a container ([ADR-0018](0018-deployment.md)). A library on a Windows
  machine must be shared or synced to it first.
- The system tests run the same cases on both layouts.
