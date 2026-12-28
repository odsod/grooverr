# ADR-0019: Domain model

## Status

Proposed

## Date

2026-12-28

## Context

- The database and the API need one set of things, with clear identities.
- The same chart is often published in several packs
  ([research](../research/chart-hash.md#duplicates-in-a-real-library)). The game does not
  help with that.
- Suggestions, history, undo and `dryRun` all describe something that a user wants to
  change.

## Decision

### Things in files

The files are the truth. The database has only an index of them.

| Thing        | Identity               | Belongs to                         |
| ------------ | ---------------------- | ---------------------------------- |
| **Pack**     | Folder name            |                                    |
| **Song**     | Pack and song folder   | One pack                           |
| **Chart**    | Chart hash             | Every song that contains it        |
| **View**     | Name, such as `arcade` | Contains songs                     |
| **Player**   | `Guid` of the profile  |                                    |
| **Favorite** | Player and chart       | A player                           |
| **Playlist** | Player and name        | A player. Lists songs, in sections |
| **Score**    | Player, chart and time | A player                           |

### Things only in the database

| Thing             | Is                                                                      |
| ----------------- | ----------------------------------------------------------------------- |
| **User**, **key** | Who can do what ([ADR-0012](0012-users-and-rights.md))                  |
| **Source**        | A place with packs, and its settings ([ADR-0009](0009-sources.md))      |
| **Find**          | One result of a search. Lives for a short time                          |
| **Download**      | An item in the queue                                                    |
| **Origin**        | The source that a pack or song came from                                |
| **Sync choice**   | The sync of a song and its reason ([ADR-0010](0010-sync-correction.md)) |
| **Change**        | Something a user did or suggested                                       |
| **Rejection**     | A song that a player, or everybody, does not want                       |

These point to songs by folder and to charts by hash, never by a number from the index. So
the index can be built again without losing them.

### Duplicates

**A chart is one thing, however many songs contain it.** What a player does with a chart
counts everywhere.

| Two songs are      | When                                       | Grooverr                             |
| ------------------ | ------------------------------------------ | ------------------------------------ |
| **Copies**         | They share at least one chart              | Treats them as one song for a player |
| **Other versions** | Same title and artist, but no shared chart | Shows a link between them. No more   |

- **The game shows every copy**, each in its own pack. Packs stay whole, and the copies
  share their data. DeadSync does most of this itself, because it stores hearts and scores
  by chart ([research](../research/chart-hash.md#copies-in-deadsync)).
- **Favorites:** a song shows a heart if any of its charts has one. A heart sets all charts
  of the song and of its copies, so that it shows on each of them in the game too. To remove
  it clears the same charts.
- **Scores** show on every copy that has the chart.
- **Rejections** count for every copy. Before a download, the charts can be unknown. Then
  the rejection counts for that find only, and for the charts when they are known.
- **Lists in grooverr** show copies as one song, with its packs. A user can open it to see
  what differs: charts, sync, audio and pack.
- **Playlists** name one copy, the one that the user chose.
- Nothing is removed because it is a copy. A user can remove one from a view, as any song.

### Changes

**One record for what a user does to songs and lists.**

- **Kinds:** add to a view, remove from a view, set favorites, edit a playlist, get a pack or
  song, choose the sync. Settings, users and sources are not changes. They are normal calls.
- **A change has** a kind, its songs, the user and key, the player, a reason, a state, and
  what was there before.
- **All kinds take the same four steps:**
  1. **Plan:** work out exactly what will be different. `dryRun` stops here.
  2. **Check:** a user without the right gets a waiting change, which is a suggestion. After
     an approval, the plan is made again.
  3. **Do:** write the files.
  4. **Record:** save the result for history and undo.
- **Undo is a new change** that puts back what was there before. A song that somebody has
  changed since then is left alone, and the answer names it. A download has no undo.
- **State is never calculated from changes.** Files and tables hold it. If all changes are
  lost, only history, suggestions and undo are gone.
- What happens in the game, or by hand in the folders, is read from the files. It is not a
  change.

## Alternatives considered

### Event sourcing: the changes are the truth

- The game and people edit the files too, so the changes would never be complete.

### Separate models for suggestions, history and undo

- Each has to describe the same actions, and they would come to differ.

### Copies only if all charts are the same

- It misses 40% of the pairs in our test library. Mostly, one release only has a chart
  more.

### Compare title and artist

- Most songs with the same title and artist have other steps. They are not duplicates.

### Show only one copy in the game

- Shorter lists, but packs would have holes, and grooverr would have to choose a copy,
  swap copies and correct playlists.

## Consequences

- A folder that is renamed is a new song. Hearts and scores stay, because they belong to
  charts.
- A song can connect two others that share no chart. All three are then copies.
- A song with three copies shows three times in the game's list of favorites.
