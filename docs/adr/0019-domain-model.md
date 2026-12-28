# ADR-0019: Domain model

## Status

Proposed

## Date

2026-12-28

## Context

- The database and the API need one set of things, with clear identities.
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

A chart is one thing, however many songs contain it. How songs that share charts are
handled is in [ADR-0020](0020-duplicates.md).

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

## Consequences

- A folder that is renamed is a new song. Hearts and scores stay, because they belong to
  charts.
