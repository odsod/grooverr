# ADR-0004: Original packs and hardlinked views

## Status

Proposed

## Date

2026-12-28

## Context

- Songs are published as packs. A pack must stay whole, so that we can check it
  against its source and update it.
- A player wants only some songs in the game. Keyboard packs, for example, do
  not belong on a dance pad.
- DeadSync cannot hide songs or packs. It can choose which folders it reads
  ([research](../research/deadsync-songs.md#hiding-songs)).

## Decision

```
packs/<Pack>/<Song>/           originals: as published, never edited
views/arcade/<Pack>/<Song>/    a view: selected songs, read by the game
```

- Each folder in `views/` is a view. The originals can also be the song folder of a game, where it is
  ([ADR-0024](0024-inside-or-outside-the-game.md)).
- **A filter defines a view.** It is a search in the library, such as "all that somebody likes or has on a
  list". Grooverr keeps the folder the same as the filter, also when a list, a heart or the library
  changes ([ADR-0025](0025-building-views.md)).
- **To choose by hand is to use a playlist.** The filter can ask for the songs on a list, or for all songs
  that are not on it. So a view needs no list of its own and no exceptions.
- **Same path.** `views/arcade/X/Y` always comes from `packs/X/Y`.
- **A song comes:** make hardlinks from the original, except for corrected files. **It goes:** delete the links.
- **Corrections live in the view.** `Pack.ini` is a real copy there. A
  corrected simfile is a new file ([ADR-0010](0010-sync-correction.md)).
- **Never write in place.** A hardlink shares its bytes with the original. Write
  a new file and rename it over the old one. The game reads a view as read-only, because it does
  write in place.
- More views are possible, such as `keyboard`. The database has the name, the filter and the sync of
  each, because no format of the games has a place for them.
- A pack that we have only in part is marked as incomplete in the database.
- The same song in two packs stays twice, also in a view: they were published two times. They
  share hearts and scores ([ADR-0020](0020-duplicates.md)).

### When a view does not follow its filter

A view must not lose songs because of a mistake somewhere else. The rules:

1. **Only a song whose original is there can leave a view.** If the original is gone, the view has the
   last copy. So a disk that is not connected takes nothing out of the game.
2. **If the filter names a playlist or player that is gone, nothing changes.** The view fails and says why.
3. **Grooverr changes only folders that have a view.** It leaves alone any other folder in `views/`, also
   after the database is lost, until an Admin makes a view with its name.

### Deployment rule

All folders are on one filesystem, under one container mount
([ADR-0018](0018-deployment.md)). Hardlinks and
renames fail across mounts. The arr apps have the same rule.

## Alternatives considered

### Songs in a view chosen one by one

- The folder is then the only truth, and nothing changes by itself. But new songs never come, a song on a
  list is not in the game until it is added there too, and nobody can say why a song is in.

### A filter that runs only when a song is new

- A song that is removed stays away with no list. But a later heart or list changes nothing, and the
  filter does not say what is in the view.

### One tree, and sync only the selected songs

- A plain mount would show all songs, and the selection would be hidden state.

### Move songs between folders (`arcade`, `keyboard`, `archive`)

- No duplicates and no links, but it breaks packs apart.

### Hide songs in the game

- DeadSync does not use `#SELECTABLE`. We would also have to edit simfiles.

### Copies or symlinks

- Copies double the space. Symlinks need the target on the game machine too.

## Consequences

- A song can leave the game when somebody changes a list. Before a filter is saved, a search shows what
  comes and goes.
- A song on a playlist brings its copies in other packs too, because lists and hearts count for all
  copies ([ADR-0020](0020-duplicates.md)).
- After the database is lost, the views still work, but each needs its filter again.
- An original can be deleted only as a clear, separate action.
- Hardlinks do not survive sync to another machine. That is fine, because the
  game gets only the view.
- A filesystem without hardlinks needs a fallback to copies.
