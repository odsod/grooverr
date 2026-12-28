# PRD: Library

- Status: Draft
- Updated: 2026-12-28
- Design: [ADR-0003](../adr/0003-upstream-formats-first.md),
  [ADR-0004](../adr/0004-packs-and-views.md),
  [ADR-0006](../adr/0006-file-sync-is-external.md),
  [ADR-0010](../adr/0010-sync-correction.md)

## Problem

- Thousands of songs are easy to collect. In the game, songs that a player will
  never dance hide the good ones.
- Songs come in packs. A player wants to keep a pack whole, but dance only a
  part of it.
- Packs disappear from the internet. What a player has must stay safe.

## Behavior

- The library lists every pack and song that the server has, and shows which
  songs are in the game.
- Add a song or a pack to the game → it shows in the game after the sync and
  the next reload or start of the game.
- Remove a song from the game → it leaves the game. The original stays, and the
  song can be added again with no download.
- Remove a song that is in a playlist → grooverr names the playlists and asks
  first.
- Copy a pack into the packs folder by hand → it shows in the library.
- A keyboard pack is marked as such, so that it is not added to a dance game by
  accident. A player can still add it.
- A pack that is there only in part is marked as incomplete.
- Add songs from packs with different sync → all of them play in sync with the
  same game settings.
- The sync of a song is unknown or in doubt → the song is marked, and a user
  with the Edit role can choose.
- Add a song when the game already has a copy from another pack → nothing is added, and
  grooverr names the copy. The player can have both, or swap them.
- Add a pack → the songs with a copy in the game are left out, and listed.
- Open a song → its copies in other packs show, with what differs.
- Undo → takes back an add or remove. A song that somebody changed since then is left
  alone, and named.

### When something fails

- A simfile cannot be read → the song is listed with the reason, and cannot be
  added to the game.
- The disk is full → the add fails with a message, and no half song is in the
  game.
- The game machine is off → changes wait, and arrive when it is on again.

## Acceptance criteria

1. **AC-1** After an add and a remove, every file of the original pack is
   byte-identical to before. _Check: system test._
2. **AC-2** Adding a song uses less than 1 MB of extra disk space, whatever the
   size of the song, on a filesystem with hardlinks. _Check: system test._
3. **AC-3** An add that is stopped at any point leaves the song complete in the
   game folder or not there. _Check: system test._
4. **AC-4** The database is deleted and grooverr starts again → the same songs
   are in the game. _Check: system test._
5. **AC-5** DeadSync and grooverr list the same songs and chart hashes for the
   same folder. _Check: system test with DeadSync's own code._
6. **AC-6** A library of 10,000 songs is ready within 60 s of the first start
   (target; bench confirms). _Check: bench._
7. **AC-7** For a song with ITG sync, every offset in the game folder is exactly
   9 ms lower than in the original, and the chart hashes are the same. _Check:
   system test._
8. **AC-8** A song whose sync is unknown is byte-identical in the game folder and
   in the original. _Check: system test._
9. **AC-9** After adding two packs that share songs, the game has each shared song once.
   _Check: system test._

## Boundaries

### Covered by other PRDs

- Find and download new packs → the [discovery](discovery.md) PRD.
- Playlists and favorites → the [players](players.md) PRD.

### Not planned

- Edit steps or make simfiles.
- Merge songs from several packs into a new pack
  ([ADR-0003](../adr/0003-upstream-formats-first.md)).
