# PRD: Library

- Status: Draft
- Updated: 2026-12-28
- Design: [ADR-0003](../adr/0003-upstream-formats-first.md),
  [ADR-0004](../adr/0004-packs-and-projections.md),
  [ADR-0006](../adr/0006-file-sync-is-external.md),
  [ADR-0010](../adr/0010-sync-correction.md)

## Problem

- Thousands of songs are easy to collect. In the game, songs that a player will
  never dance hide the good ones.
- Songs come in packs. A player wants to keep a pack whole, but dance only a
  part of it.
- Packs disappear from the internet. What a player has must stay safe.

## Behavior

- The library lists every pack, song and chart that the server has, and shows which are in the game.
- **A filter decides which songs are in the game**, such as "all that somebody likes or has on a list", or
  "all but those on the list `Hidden`".
- Change the filter → the page first says how many songs come and go, and shows them.
- Add a song to the game → the page puts it on a list that the filter asks for. It shows in the game after
  the sync and the next reload or start of the game.
- Remove a song from the game → it leaves the game. The original stays, and the
  song can be added again with no download.
- A song is in the game because of a list or a heart → the page says which.
- Search for something to play → each result is a chart, with its level and if the player has played it.
- Copy a pack into the packs folder by hand → it shows in the library by itself. If the disk does not
  report changes, it shows after a refresh, or the next day.
- A filter can leave out whole packs, such as keyboard packs. Most of them say that they are for a dance
  pad, so the player must name them.
- A pack that is there only in part is marked as incomplete.
- Choose the sync that the game expects → songs from packs with different sync all play in sync with the
  same game settings. Without a choice, songs are as published.
- The sync of a song is unknown or in doubt → the song is marked, and a user
  with the Editor role can choose.
- A song that is in several packs → one line in grooverr, with its packs. In the game, it is
  in each of them.
- Open a song → its copies in other packs show, with what differs.
- Filter the library, such as by a playlist or by "on no list" → all songs found can be put on a
  list at once.

- Read a root folder again, or refresh the folder of the game → it starts at once, and the page shows the
  progress.
- Many songs come or go → the page shows how many are left. The game can be used meanwhile.
- Make, change or delete a course → the game shows it after the sync and its next start.
- Correct the name, series or year of a pack → the game shows it after the sync and its next start. The original stays.
- Delete a song or a pack → its original files are gone, after a clear question. It needs the Admin role.

### When something fails

- A simfile cannot be read → the song is listed with the reason, and cannot be
  added to the game.
- A list in the filter is gone → the game keeps its songs, and the page says what to correct.
- The disk is full → the page says so, and how many songs are missing. No half song is in the game.
  Grooverr goes on by itself after the next refresh, or at once when the user presses refresh.
- The server stops while songs come and go → it goes on after the start.
- The game machine is off → changes wait, and arrive when it is on again.

## Acceptance criteria

1. **AC-1** After an add and a remove, every file of the original pack is
   byte-identical to before. _Check: system test._
2. **AC-2** Adding a song uses less than 1 MB of extra disk space, whatever the
   size of the song, on a filesystem with hardlinks. _Check: system test._
3. **AC-3** An add that is stopped at any point leaves the song complete in the
   game folder or not there. _Check: system test._
4. **AC-4** The database is deleted and grooverr starts again → the same songs
   are in the game, and stay there until the projection is made again. _Check: system test._
5. **AC-5** DeadSync and grooverr list the same songs and chart hashes for the
   same folder. _Check: system test with DeadSync's own code._
6. **AC-6** A library of 10,000 songs is ready within 60 s of the first start
   (target; bench confirms). _Check: bench._
7. **AC-7** For a song with ITG sync, every offset in the game folder is exactly
   9 ms lower than in the original, and the chart hashes are the same. _Check:
   system test._
8. **AC-8** A song whose sync is unknown is byte-identical in the game folder and
   in the original. _Check: system test._
9. **AC-9** Three packs that share a song: grooverr lists the song once, and the game
   folder has it in all three. _Check: system test._
10. **AC-10** A song is put on a list that the filter asks for → it is in the folder of the game within
    60 s. The same when it is taken off. _Check: system test._
11. **AC-11** For a player who has played only the easy chart of a song, a search for charts not played
    finds its other charts. _Check: system test._
12. **AC-12** The list in the filter is deleted, or the originals cannot be read → no song leaves the
    folder of the game. _Check: system test._
13. **AC-13** The server is killed at any time while it changes the folder of the game → after the start, the
    folder becomes the same as without the stop. _Check: system test._
14. **AC-14** One song cannot be written → all others are in the folder of the game, and the page names that
    song and the cause. _Check: system test._
15. **AC-15** A pack is copied to a local disk → its songs show within 60 s after the last file. _Check:
    system test._

## Boundaries

### Covered by other PRDs

- Find and download new packs → the [discovery](discovery.md) PRD.
- Playlists and favorites → the [players](players.md) PRD.

### Not planned

- Edit steps or make simfiles.
- Merge songs from several packs into a new pack
  ([ADR-0003](../adr/0003-upstream-formats-first.md)).
