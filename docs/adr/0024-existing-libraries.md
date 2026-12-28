# ADR-0024: Existing libraries

## Status

Proposed

## Date

2026-12-28

## Context

- Most users have a song folder that belongs to a game. The game reads it, and also writes in it:
  DeadSync puts downloads there, and changes the offset in a simfile when a player saves the sync
  ([research](../research/deadsync-songs.md#several-song-folders)).
- Our own layout, `packs/` and views ([ADR-0004](0004-packs-and-views.md)), is good for a new
  library. An existing one does not have it.
- A view hides songs only if the game does not read the originals too.

## Decision

**Grooverr works beside a library, where it is. It never asks for our layout.**

### Two setups, one shape

Grooverr always has the same folders: one or more for the **originals**, and one, `views/`, that is the
parent of all views. Only their place differs.

```
Inside the game's tree                 Outside the game's tree

<folder of the game>/                  /data/                       on a server
  Songs/          originals              packs/        originals
  views/arcade/   a view                 views/arcade/ a view  --- file sync --->  game machine
  save/profiles/  players                profiles/     players <-- file sync -->
```

|                         | Inside the game's tree                     | Outside the game's tree                                               |
| ----------------------- | ------------------------------------------ | --------------------------------------------------------------------- |
| For                     | An existing library on the game machine    | A library on a NAS or server                                          |
| Originals               | The song folder of the game                | `packs/`                                                              |
| Who writes in originals | The user, the game and grooverr            | The user and grooverr                                                 |
| With no view            | The game shows all songs                   | The game shows nothing from grooverr                                  |
| Files reach the game    | They are there                             | With file sync or a mount ([ADR-0006](0006-file-sync-is-external.md)) |
| Login keys of players   | Are in the tree. Grooverr never opens them | Stay on the game machine                                              |

- **There is no setting for the setup.** It follows from where the folders are, and no feature needs to
  ask. What a user sees differs only while there is no view.
- `views/` is beside the originals, never in them: the game would read it as packs.
- **Inside the tree, a view is optional.** The first one starts with all songs, so that the game looks
  the same after the change.
- **Outside the tree, there is a view from the start.** If there are no originals at the first start,
  grooverr makes the empty view `arcade`. A library that is there already gets its first view from
  the user, with all songs or none.
- Without a view, grooverr says that the game shows all songs only if it reads this folder. It cannot
  see which folders a game reads.

### What grooverr writes, and where

| Step             | In the folders of the user                                | In its own folders                                               |
| ---------------- | --------------------------------------------------------- | ---------------------------------------------------------------- |
| Look             | Nothing                                                   | Database and preview cache                                       |
| Lists            | `playlists/*.txt` and the favorites files, in the profile |                                                                  |
| Choose the songs | Nothing                                                   | A view: hardlinks, a `Pack.ini` per pack, and corrected simfiles |
| Download         | The new pack, complete. Only if the folder is writable    | The unfinished download, in a hidden folder in `views/`          |

- No marks, metadata or other files of our own beside the songs. To remove grooverr is to delete its
  own folders.

### How the game changes over to the view, inside its tree

| The originals are in             | The user                                                                       |
| -------------------------------- | ------------------------------------------------------------------------------ |
| An additional folder of the game | Puts the path of the view in its place in the settings                         |
| The game's own `Songs/`          | Renames that folder once, and adds the view. The game always reads its own one |

- The view goes in `AdditionalSongFoldersReadOnly`. **Never in the writable setting:** the game
  writes in place, and a hardlink would carry that into the original.
- The own folder of the game can be a second library folder. Then packs that a player gets inside
  the game show in grooverr. They are always in the game.
- Grooverr does not do these steps. It does not know the game machine, and the change is the
  user's.

### The game also changes originals

- "Never edited" is a promise about grooverr. It is not the only writer.
- A changed simfile is read again at the next scan. If its song has a corrected copy in a view,
  the copy is made again.

## Alternatives considered

### Import into our layout, as Sonarr does

- One layout is less to explain. But it moves or doubles a library that already works, and there is
  no easy way back.

### The game's folder is the view, and the originals move away

- No setting in the game to change. But the folder that the user knows becomes ours, and a mistake
  hits the only copy.

### A view with only the corrected songs, beside the originals

- In DeadSync, a song in an additional folder replaces the same song in the game's own folder. So
  the sync can be corrected with no rename.
- But then a song that is not in the view can still be in the game, and nothing can be hidden. View
  would mean two things. It can come later.

### Hide a song by a change to its original

- For example, another file name for the simfile. It needs no view, but edits originals.

## Consequences

- To hide a song costs an existing user one change in the game. All before that costs none.
- Hardlinks need the library and our folder on one filesystem **and** in one mount. Linux also lets
  a program link only files that it owns or can write. A library that is connected as read-only must
  be connected in another way before the first view.
- After the change, a pack that is copied in by hand is not in the game until it is added.
- Players need a DeadSync profile. With only ITGmania, grooverr shows no hearts, lists or scores.
- Grooverr runs on Linux or in a container ([ADR-0018](0018-deployment.md)). A library on a Windows
  machine must be shared or synced to it first.
