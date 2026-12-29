# ADR-0004: Original packs and hardlinked projections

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
packs/<Pack>/<Song>/                 originals: as published, never edited
projections/arcade/<Pack>/<Song>/    a projection: selected songs, read by the game
```

- Each folder in `projections/` is a projection. The originals can also be the song folder of a game, where it is
  ([ADR-0024](0024-inside-or-outside-the-game.md)).
- **A filter defines a projection.** It is a search in the catalog, such as "all that somebody likes or has on a
  list". Grooverr keeps the folder the same as the filter, also when a list, a heart or the catalog
  changes ([ADR-0025](0025-building-projections.md)).
- **To choose by hand is to use a playlist.** The filter can ask for the songs on a list, or for all songs
  that are not on it. So a projection needs no list of its own and no exceptions.
- **Always `<Pack>/<Song>/`,** with the names of the originals. If an original pack is in a folder for its series, that
  folder is not in the projection, and `Pack.ini` has the name of the series. ITGmania does not read such folders, and DeadSync
  shows no pack that is in two of them ([research](../research/songs-filesystem.md)).
- **The files of the pack come too:** all in the pack folder that is not a song, such as a banner or a folder of
  images. One song in five uses such a file. They come before the first song of the pack, and go with the last.
- **All files of a song come,** also those in its folders and those that no game uses, such as a `.dwi`. So the game sees the
  same folder as the original, and we need no rule for which files count.
- **If a folder has several simfiles, DeadSync decides:** an `.ssc` before an `.sm`, and then the first by name. Grooverr reads
  the same one. If that one cannot be used, the song has a problem that names the file, also if another one beside it is good.
- **A song comes:** make hardlinks from the original, except for corrected files. **It goes:** delete the links.
- **Corrections live in the projection.** `Pack.ini` is a real copy there. A
  corrected simfile is a new file ([ADR-0010](0010-sync-correction.md)).
- **Never write in place.** A hardlink shares its bytes with the original. Write
  a new file and rename it over the old one. The game reads a projection as read-only, because it does
  write in place.
- More projections are possible, such as `keyboard`. The database has the name, the filter and the sync of
  each, because no format of the games has a place for them.
- A pack that we have only in part is marked as incomplete in the database.
- The same song in two packs stays twice, also in a projection: they were published two times. They
  share hearts and scores ([ADR-0020](0020-duplicates.md)).

### When a projection does not follow its filter

A projection must not lose songs because of a mistake somewhere else. The rules:

1. **Only a song whose original is there can leave a projection.** If the original is gone, the projection has the
   last copy. So a disk that is not connected takes nothing out of the game.
2. **If the filter names a playlist or player that is gone, nothing changes.** The projection fails and says why.
3. **What cannot be read is not gone.** A library, pack, song, playlist, course or profile that is there but cannot be read keeps
   what the index has of it, and shows a problem.
4. **Grooverr changes only folders that have a projection.** It leaves alone any other folder in `projections/`, also
   after the database is lost, until an Admin makes a projection with its name.

### Deployment rule

The libraries and the projections are on one filesystem, under one container mount
([ADR-0018](0018-deployment.md)). Hardlinks and
renames fail across mounts. The arr apps have the same rule. A library on another disk works too, but
its songs are copies in a projection.

## Alternatives considered

### The name "view"

- It was the first name. But in an API, a `view` is how much of a resource an answer has (AEP-157), and lists use it
  so. A projection is also the usual word for what is made from a source and follows it.

### Songs in a projection chosen one by one

- The folder is then the only truth, and nothing changes by itself. But new songs never come, a song on a
  list is not in the game until it is added there too, and nobody can say why a song is in.

### A filter that runs only when a song is new

- A song that is removed stays away with no list. But a later heart or list changes nothing, and the
  filter does not say what is in the projection.

### One tree, and sync only the selected songs

- A plain mount would show all songs, and the selection would be hidden state.

### Move songs between folders (`arcade`, `keyboard`, `archive`)

- No duplicates and no links, but it breaks packs apart.

### Hide songs in the game

- DeadSync does not use `#SELECTABLE`. We would also have to edit simfiles.

### Copies or symlinks

- Copies double the space. Symlinks need the target on the game machine too.

## Consequences

- A song that uses a file in the folder of another song misses it if that song is not chosen. That is rare:
  10 of 7371 such paths in the collection that we counted.
- If a player sets DeadSync to take series from folders, a projection shows none. The default is `Pack.ini`.
- A song can leave the game when somebody changes a list. Before a filter is saved, a search shows what
  comes and goes.
- A song on a playlist brings its copies in other packs too, because lists and hearts count for all
  copies ([ADR-0020](0020-duplicates.md)).
- After the database is lost, the projections still work, but each needs its filter again.
- An original can be deleted only as a clear, separate action. It takes the song out of all projections first, and then deletes the
  original in each library that has it.
- Hardlinks do not survive sync to another machine. That is fine, because the
  game gets only the projection.
- A filesystem without hardlinks needs a fallback to copies.
