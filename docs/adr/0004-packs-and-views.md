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
- **Selected means present.** A song is in a view if its folder is there. No
  other file or flag says so.
- **Same path.** `views/arcade/X/Y` always comes from `packs/X/Y`.
- **Add:** make hardlinks from the original, except for corrected files. **Remove:** delete the links.
- **Corrections live in the view.** `Pack.ini` is a real copy there. A
  corrected simfile is a new file ([ADR-0010](0010-sync-correction.md)).
- **Never write in place.** A hardlink shares its bytes with the original. Write
  a new file and rename it over the old one. The game reads a view as read-only, because it does
  write in place.
- More views are possible, such as `keyboard`. Their names are settings.
- A pack that we have only in part is marked as incomplete in the database.
- The same song in two packs stays twice, also in a view: they are two releases. They
  share hearts and scores ([ADR-0020](0020-duplicates.md)).

### Deployment rule

All folders are on one filesystem, under one container mount
([ADR-0018](0018-deployment.md)). Hardlinks and
renames fail across mounts. The arr apps have the same rule.

## Alternatives considered

### One tree, and sync only the selected songs

- A plain mount would show all songs, and the selection would be hidden state.

### Move songs between folders (`arcade`, `keyboard`, `archive`)

- No duplicates and no links, but it breaks packs apart.

### Hide songs in the game

- DeadSync does not use `#SELECTABLE`. We would also have to edit simfiles.

### Copies or symlinks

- Copies double the space. Symlinks need the target on the game machine too.

## Consequences

- An original can be deleted only as a clear, separate action.
- Hardlinks do not survive sync to another machine. That is fine, because the
  game gets only the view.
- A filesystem without hardlinks needs a fallback to copies.
