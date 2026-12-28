# ADR-0021: Database model

## Status

Proposed

## Date

2026-12-28

## Context

- Most of what grooverr shows is in files: songs, hearts, playlists and scores. Reading
  10,000 songs for each request is too slow, so it needs an index.
- Some facts are only in the database, and must survive
  ([domain model](../domain-model.md)).

## Decision

**One SQLite file, `/config/grooverr.db`, with two groups of tables.**

| Group       | Holds                               | How it changes in a new version |
| ----------- | ----------------------------------- | ------------------------------- |
| **Index**   | What the files say, made for search | Emptied and built again         |
| **Lasting** | What no file says                   | Upgraded in steps               |

### Index tables

| Table            | One row for                    | Key                           | Main columns                                                                                                                       |
| ---------------- | ------------------------------ | ----------------------------- | ---------------------------------------------------------------------------------------------------------------------------------- |
| `pack`           | A folder in `packs/`           | `pack`                        | All of `Pack.ini`, such as title, series, year and published sync. Date added                                                      |
| `song`           | A song folder                  | `pack`, `song`                | Title, subtitle and artist, each also in Latin letters, length, tempo, offset, sample, simfile, music, date added, error, `copies` |
| `chart`          | A chart in a song              | `pack`, `song`, `chart`       | Hash, steps type, difficulty, level, step artist, counts of steps                                                                  |
| `course`         | A `.crs` file                  | `course` (its path)           | Name, maker, kind, lives, error                                                                                                    |
| `course_entry`   | A line of a course             | `course`, `position`          | Pack and song, or the rule that picks one, and the level                                                                           |
| `view_song`      | A song in the folder of a view | `view`, `pack`, `song`        | Sync that was written                                                                                                              |
| `player`         | A profile                      | `player` (the `Guid`)         | Name, folder                                                                                                                       |
| `favorite`       | A heart                        | `player`, `kind`, `target`    | Kind is chart, pack or series. The target is its hash or name                                                                      |
| `playlist`       | A playlist                     | `owner`, `name`               | The owner is a player or everybody                                                                                                 |
| `playlist_entry` | A line of a playlist           | `owner`, `name`, `position`   | Section, or pack and song                                                                                                          |
| `score`          | A play                         | `player`, `hash`, `played_at` | Hash of the chart or course, score, EX score, grade, passed or failed, rate, judgments                                             |
| `song_text`      | A song, for full text search   |                               | Titles and artists in both spellings, pack, step artist                                                                            |

- A series has no table. It is the `series` of its packs.
- `chart` has an index on `hash`. It connects hearts, scores and copies.
- The key of `chart` is its ID, from the steps type and the difficulty, and not the hash, because a song can contain the same chart
  twice ([research](../research/chart-hash.md#duplicates-in-a-real-library)).
- Each index table with a resource of the API also has its ID ([ADR-0022](0022-api-schema.md#ids)), with an
  index to find it. `user`, `api_key` and `source` keep the ID that they got when they were made.
- The date added is the time of the folder, or the time of the origin if there is one.
- `copies` is the same number for all copies of a song ([ADR-0020](0020-duplicates.md)).
- `song` keeps the size and time of its files, so that only changed songs are read again.
- The index has a version. If it is not the right one, grooverr empties these tables and
  fills them from the files.

### Lasting tables

| Table           | One row for                         | Main columns                                                                                     |
| --------------- | ----------------------------------- | ------------------------------------------------------------------------------------------------ |
| `user`          | A user                              | Name, password hash, role, `player`                                                              |
| `api_key`       | A key                               | User, name, key hash, role, last use                                                             |
| `session`       | A login in a browser                | User, token hash, end                                                                            |
| `setting`       | A setting from the web page         | Name, value                                                                                      |
| `source`        | A source                            | Kind, name, on or off, settings, secrets, state of failures                                      |
| `download`      | An item in the queue                | Source, its ID there, pack, song, state, error, name of the user who asked                       |
| `origin`        | Where a pack or song came from      | Pack, song, source, its ID there, time, whole pack or not                                        |
| `view`          | A view                              | ID, name, filter, sync, state, if it must be deleted, times ([ADR-0025](0025-building-views.md)) |
| `sync_choice`   | A choice by a person                | Pack, song, sync, name of the user, time                                                         |
| `favorite_edit` | A heart that the game may overwrite | Player, kind, target, set or clear, time ([ADR-0005](0005-player-data.md))                       |

- **Upgrades** are numbered steps, forward only. A copy is made first
  ([ADR-0018](0018-deployment.md#upgrades)).
- The file is readable only by grooverr's own user, because it holds cookies.

### Rules

- **A lasting table never points to an index table.** It names songs by pack and folder, and
  charts by hash. A song that is gone is shown as gone. A test builds the index again and
  checks that no lasting table changed.
- **Files first, then the index.** If grooverr stops in between, the next start reads the
  folders and corrects the index. A download that was running starts again.
- The index is updated from the files, never from what we meant to write. A long update is
  saved in small parts, so that others can write in between.
- One connection writes, and several read. Write-ahead logging is on.
- Tables are `STRICT`, and foreign keys are on inside each group. Times are UTC in RFC 3339.
- SQL is only in the database module.
- Finds and the state of short commands are kept in memory.

## Alternatives considered

### Two files, one for each group

- The backup would be a little smaller, and a damaged index could not harm the rest. But a
  finished download could not be saved in one transaction, and the code needs two connections. The
  separate groups give most of the value.

### No index, only memory

- Simple, but each start would read all songs, and we would write our own search.

### PostgreSQL

- One more server to run for a home library. The arr apps offer it, but start with SQLite.

## Consequences

- We can change the index freely in any release. The first start after it takes longer.
- The backup also holds the index, which is not needed.
- The database does not check the links from lasting tables to songs. Our tests do.
