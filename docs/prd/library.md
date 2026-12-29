# PRD: Library

- Status: Draft
- Updated: 2026-12-29
- Design: [ADR-0004](../adr/0004-original-files.md),
  [ADR-0010](../adr/0010-sync-correction.md),
  [ADR-0025](../adr/0025-refreshing-folders.md),
  [ADR-0006](../adr/0006-file-sync-is-external.md)

## Problem

- Thousands of songs are easy to collect, and hard to keep in order. Many packs have no series, a wrong name, or a sync
  that is a little off, and the game shows them as they are.
- To correct them by hand is slow, and nobody knows later what was changed.
- Packs disappear from the internet. What a player has must stay safe.

## Behavior

- The library is one or more folders of packs. The game reads the same folders.
- Search for something to play → each result is a chart, with its level and if the player has played it.
- Copy a pack into a folder by hand → it shows by itself. If the disk does not report changes, it shows after a refresh, or
  the next day.
- A pack that is there only in part is marked as incomplete.
- A song that is in several packs → one line in Grooverr, with its packs. In the game, it is in each of them.
- Open a song → its copies in other packs show, with what differs.
- Filter songs, such as by a playlist or by "on no list" → all songs found can be put on a list at once.
- Refresh a folder → it starts at once, and the page shows the progress.

### Corrections

- Correct the name, series or year of a pack → the game shows it after the sync and its next start.
- Choose several packs → they get the same series in one step.
- The sync of a song is unknown → the song is marked.
- A user says that a pack or a song has ITG sync → it plays in sync with all others. The game shows it after the sync and "Reload Songs/Courses".
- A pack or song that Grooverr changed is marked → restore it, and all is as it was.
- Corrections need the Editor role.

### Files that go and come

- Delete a song or a pack → its files are gone, after a clear question. It needs the Admin role.
- Make, change or delete a course → the game shows it after the sync and its next start.

### When something fails

- A simfile cannot be read → the song is listed with the reason.
- A folder cannot be written → all else works. A correction says which folder, and changes nothing.
- A player saved another sync in the game, in a song that Grooverr had corrected → Grooverr leaves it alone. To restore the original asks first, because the
  sync of the player goes.
- The server stops in the middle of a correction → no file is broken. Do the same again, and the rest follows.
- The database is lost → names, series and sync are as before, because they are in the files.
- The game machine is off → changes wait, and arrive when it is on again.

## Acceptance criteria

1. **AC-1** After corrections of the name, series, year and sync of a pack, and a restore, each of its files is
   byte-identical to before, and no file is left over. _Check: system test, validate._
2. **AC-2** For a song with ITG sync, every offset is exactly 9 ms lower than in the original, to 1 ms, also after a second
   correction, and the chart hashes are the same. _Check: system test, validate._
3. **AC-3** A correction or a restore that is stopped at any point leaves only complete files. The same call again ends as if
   nothing had happened. _Check: system test._
4. **AC-4** The database is deleted and Grooverr starts again → names, series, years and sync are the same, and a restore works.
   _Check: system test._
5. **AC-5** DeadSync and Grooverr list the same songs and chart hashes for the same folder. _Check: system test, validate._
6. **AC-6** A library of 10,000 songs is ready within 60 s of the first start
   (target; bench confirms). _Check: bench._
7. **AC-7** A corrected song gets another offset from the game → a correction changes nothing, and a restore fails until it is forced. _Check:
   system test._
8. **AC-8** In a folder that cannot be written, a correction fails with the name of the folder, and no file changes. _Check: system test._
9. **AC-9** Three packs that share a song: Grooverr lists the song once. _Check: system test._
10. **AC-10** For a player who has played only the easy chart of a song, a search for charts not played
    finds its other charts. _Check: system test._
11. **AC-11** A pack is copied to a local disk → its songs show within 60 s after the last file. _Check:
    system test._
12. **AC-12** A corrected pack is renamed by hand → it is still marked as corrected, a second correction moves nothing, and a restore works. _Check:
    system test._

## Boundaries

### Covered by other PRDs

- Find and download new packs → the [discovery](discovery.md) PRD.
- Playlists and favorites → the [players](players.md) PRD.

### Not planned

- Hide songs in the game. A player chooses with playlists.
- Edit steps or make simfiles.
- Merge songs from several packs into a new pack
  ([ADR-0003](../adr/0003-upstream-formats-first.md)).
