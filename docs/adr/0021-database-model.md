# ADR-0021: Database model

## Status

Proposed

## Date

2026-12-28

## Context

- Most of what grooverr shows is in files: songs, hearts, playlists and scores. Reading
  10,000 songs for each request is too slow, so it needs an index.
- Some facts are only in the database, and must survive
  ([ADR-0019](0019-domain-model.md)).

## Decision

**Two SQLite files in `/config`. One can always be made again, and one is backed up.**

| File          | Holds                                | If it is lost                  |
| ------------- | ------------------------------------ | ------------------------------ |
| `index.db`    | What the files say, made for search  | It is built again at the start |
| `grooverr.db` | What no file says, or costs too much | Restore a backup               |

### `index.db`

| Table            | One row for                  | Key                           | Main columns                                                                  |
| ---------------- | ---------------------------- | ----------------------------- | ----------------------------------------------------------------------------- |
| `pack`           | A folder in `packs/`         | `pack`                        | Title, series, year, published sync                                           |
| `song`           | A song folder                | `pack`, `song`                | Title, artist, length, tempo, offset, sample, simfile, music, error, `copies` |
| `chart`          | A chart in a song            | `pack`, `song`, `position`    | Hash, style, difficulty, level, step artist, counts of steps                  |
| `view_song`      | A song in a view             | `view`, `pack`, `song`        | Sync that was written                                                         |
| `player`         | A profile                    | `player` (the `Guid`)         | Name, folder                                                                  |
| `favorite`       | A heart                      | `player`, `hash`              |                                                                               |
| `playlist`       | A playlist                   | `player`, `name`              |                                                                               |
| `playlist_entry` | A line of a playlist         | `player`, `name`, `position`  | Section, or pack and song                                                     |
| `score`          | A play                       | `player`, `hash`, `played_at` | Score, grade, rate, judgments                                                 |
| `song_text`      | A song, for full text search |                               | Title, artist, pack, step artist                                              |

- `chart` has an index on `hash`. It connects hearts, scores and copies.
- The key of `chart` is its position in the song, because a song can contain the same chart
  twice ([research](../research/chart-hash.md#duplicates-in-a-real-library)).
- `copies` is the same number for all copies of a song ([ADR-0020](0020-duplicates.md)).
- `song` keeps the size and time of its files, so that only changed songs are read again.
- **No upgrades.** The file has a version. If it is not the right one, or the file is
  damaged, grooverr deletes it and builds it again.

### `grooverr.db`

| Table           | One row for                         | Main columns                                                              |
| --------------- | ----------------------------------- | ------------------------------------------------------------------------- |
| `user`          | A user                              | Name, password hash, role, `player`                                       |
| `api_key`       | A key                               | User, name, key hash, role, last use                                      |
| `session`       | A login in a browser                | User, token hash, end                                                     |
| `setting`       | A setting from the web page         | Name, value                                                               |
| `source`        | A source                            | Kind, name, on or off, settings, secrets, state of failures               |
| `download`      | An item in the queue                | Source, its ID there, pack, song, state, error, change                    |
| `origin`        | Where a pack or song came from      | Pack, song, source, its ID there, time, whole pack or not                 |
| `sync_choice`   | A choice by a person                | Pack, song, sync, user, time                                              |
| `measurement`   | A measured song                     | Pack, song, size and time of its files, sync, confidence                  |
| `favorite_edit` | A heart that the game may overwrite | Player, hash, set or clear, time ([ADR-0005](0005-player-data.md))        |
| `change`        | An action or suggestion             | Kind, user, key, player, reason, state, time, who decided, what it undoes |
| `change_item`   | One song or list in a change        | Change, pack, song, playlist, state, before, after                        |
| `rejection`     | A chart or find that is not wanted  | Player or everybody, hash, or source and its ID there, change             |

- Measurements can be made again, but only by reading all music. That is why they are here.
- `before` and `after` are JSON, because each kind of change stores something else.
- **Upgrades** are numbered steps, forward only. A copy is made first
  ([ADR-0018](0018-deployment.md#upgrades)).
- The file is readable only by grooverr's own user, because it holds cookies.

### Rules for both

- **No link between the files.** `grooverr.db` names songs by pack and folder, and charts by
  hash. It never holds a row number from `index.db`. A song that is gone is shown as gone.
- **Order of a change:** save it in `grooverr.db` as started, write the files, update
  `index.db`, then save it as done. At the next start, a change that was started and not
  done is finished or marked as failed.
- The index is updated from the files, never from what we meant to write.
- One connection writes to each file, and several read. Write-ahead logging is on.
- Tables are `STRICT`, and foreign keys are on. Times are UTC in RFC 3339.
- SQL is only in one module for each file.
- Finds and the state of short commands are kept in memory.

## Alternatives considered

### One file

- One transaction could cover everything. But the backup would be larger, a damaged index
  would damage the rest, and each change of the index would need an upgrade step.

### No index, only memory

- Simple, but each start would read all songs, and we would write our own search.

### PostgreSQL

- One more server to run for a home library. The arr apps offer it, but start with SQLite.

## Consequences

- We can change the index freely in any release. The first start after it takes longer.
- A query cannot join the two files by a key that the database checks. Our code and tests
  do that.
- Only `grooverr.db` needs a backup in `/config`.
