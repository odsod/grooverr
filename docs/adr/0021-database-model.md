---
status: accepted
date: 2026-12-28
---

# ADR-0021: Database model

## Context

- Most of what Grooverr shows is in files: songs, hearts, playlists and scores. Reading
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

| Table              | One row for                                                                              | Key                            | Main columns                                                                                                                                                                                                    |
| ------------------ | ---------------------------------------------------------------------------------------- | ------------------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `pack`             | A pack on disk                                                                           | `song_folder`, `pack`          | All of `Pack.ini`, such as title, series, year and sync. If Grooverr corrected it. The folder of its series. Date added. If it is the first with this folder name                                               |
| `song`             | A song folder                                                                            | `pack`, `song`                 | Title, subtitle and artist, each also in Latin letters, genre, credit, origin, length, shown tempo, tempo, offset, sample, simfile, music, its folder, if Grooverr corrected it, date added, problems, `copies` |
| `chart`            | One set of steps                                                                         | `chart` (its hash)             | Steps type, tempo, length, counts of steps, techniques, patterns and streams                                                                                                                                    |
| `steps`            | A chart in a song                                                                        | `pack`, `song`, `position`     | Chart, difficulty, level, credit, description, chart name, shown tempo, attacks                                                                                                                                 |
| `course`           | A `.crs` file                                                                            | `game`, `course` (its path)    | Name, also in Latin letters, scripter, description, levels, type, lives, problems                                                                                                                               |
| `course_hash`      | A course, as one game sees it                                                            | `hash`                         | Course ([ADR-0005](0005-player-data.md#the-score-of-a-course))                                                                                                                                                  |
| `course_entry`     | A line of a course                                                                       | `course`, `position`           | Pack and song, or the rule that picks one, slot, levels, modifiers, lives and seconds that it gives                                                                                                             |
| `player`           | A person, made from their profiles                                                       | `player`                       | Name and initials, those of the first profile that can be written                                                                                                                                               |
| `game_profile`     | A profile in a game                                                                      | `game`, `profile` (the `Guid`) | Player, name, initials, folder, problems, if Grooverr can write in it                                                                                                                                           |
| `game_state`       | A game, as it was at the last look                                                       | `game`                         | Problems, if Grooverr can write in it                                                                                                                                                                           |
| `profile_favorite` | A heart in a profile                                                                     | `profile`, `type`, `target`    | Type is chart, pack or series. The target is its hash or name. The view `favorite` has each heart of a player once                                                                                              |
| `playlist`         | A playlist                                                                               | `game`, `profile`, `name`      | Without a profile, it is for everybody                                                                                                                                                                          |
| `playlist_entry`   | A line of a playlist                                                                     | `playlist`, `position`         | Section, or pack and song                                                                                                                                                                                       |
| `score_file`       | A score file of a game                                                                   | `profile`, `hash`, `play_time` | Type, hash of the chart or course, score, EX and hard EX score, grade, passed or failed, rate, judgments                                                                                                        |
| `play`             | A dance, made from all records of it ([ADR-0048](0048-one-play-from-several-records.md)) | `path`                         | The same as `score_file`, when a site received it, and the games and sites that have it                                                                                                                         |
| `changed_chart`    | A chart whose plays must be made again                                                   | `player`, `hash`               |                                                                                                                                                                                                                 |
| `song_text`        | A song, for full text search                                                             |                                | Titles and artists in both scripts, pack, genre, and the credit, description and chart name of the steps, as [ADR-0055](0055-search.md) says                                                                    |

- A series has no table. It is the `series` of its packs, its counts are theirs added up, and its place is their lowest
  number.
- `steps` has an index on `chart`. It connects hearts, plays and copies.
- The key of `steps` has the position and not the chart, because a song can contain the same chart
  twice ([research](../research/chart-hash.md#duplicates-in-a-real-library)).
- Each index table with a resource of the API also has its ID ([ADR-0022](0022-api-schema.md#ids)), with an
  index to find it. `user` and `site` have a fixed ID, and `api_key` keeps the one that it got when it was made.
- The date added is the time of the folder, or the time of the origin if there is one.
- `copies` is the same number for all copies of a song ([ADR-0020](0020-duplicates.md)).
- `song` keeps the size and time of its files, so that only changed songs are read again. `pack`, `course` and `playlist`
  keep the time too. The `update_time` of the API is that time.
- The index has a version. If it is not the right one, Grooverr empties these tables and
  fills them from the files.

### Lasting tables

| Table             | One row for                                                | Main columns                                                                                                                   |
| ----------------- | ---------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------ |
| `user`            | A user                                                     | ID, name, password hash, role, `player`, times                                                                                 |
| `api_key`         | A key                                                      | User, name, key hash, role, last use                                                                                           |
| `session`         | A login in a browser                                       | User, token hash, browser, start, end                                                                                          |
| `song_folder`     | A song folder ([ADR-0057](0057-games-and-song-folders.md)) | Name, directory, position, times                                                                                               |
| `game`            | A game                                                     | Name, type, directory, position, where its machines have the courses, if its plays count, time zone                            |
| `profile_player`  | A profile of a game, also one that is gone                 | Path of the profile, and of its player                                                                                         |
| `site`            | A site                                                     | ID, on or off, time of the last edit, state, problems, when to try again                                                       |
| `site_answer`     | What a source answered to one question                     | Source, question, answer, when it was read. Kept for 30 days                                                                   |
| `site_profile`    | A profile on a site that a user chose                      | Path, what the site says of them, `monitored`, problems, how far the reading is ([ADR-0046](0046-players-of-sites.md#reading)) |
| `player_link`     | A player here who is one of a site                         | Player, site, player of the site                                                                                               |
| `site_play`       | A play that a site recorded                                | Player of the site, ID there, hash of the chart, when the site received it, score, grade, rate, judgments                      |
| `deleted_play`    | A play that a user deleted                                 | Player, hash of the chart, the times that it had, rate, judgments                                                              |
| `download`        | An item in the queue                                       | Type, release, link or file, state, bytes, problems, packs, song, user, times                                                  |
| `origin`          | Where a pack or song came from                             | Pack, song, page on the web, time, whole pack or not, sync that the site states                                                |
| `profile_edit`    | A heart or name that the game may overwrite                | Profile, type, target or name, the name before, set or clear, time ([ADR-0005](0005-player-data.md))                           |
| `created`         | A course, playlist, player or favorite that a call made    | Type, file or name, time                                                                                                       |
| `activity`        | A call that wrote something                                | User, API key, method, time. Kept for a year                                                                                   |
| `activity_change` | What an activity did to one resource                       | Activity, create, update or delete, path, name at that time, names of fields                                                   |
| `job`             | A round of work in the background that is worth a line     | Type, state, problems, library or site, counts, times. Kept for 30 days ([ADR-0050](0050-jobs.md))                             |

- A row in `created` moves with a new name of the playlist, and goes when a refresh finds that the thing is gone. So
  a new file with an old name does not get an old time. That of a player stays, because its `Guid` is in no other.
- **Upgrades** are numbered steps, forward only. A copy is made first
  ([ADR-0026](0026-database-migrations.md)).
- The file is readable only by Grooverr's own user, because it holds the hashes of passwords and keys.

### Rules

- **What a file can say is in no lasting table.** A corrected name, series, year or sync is in the files
  ([ADR-0004](0004-original-files.md)). So a lost database costs no correction.
- **A lasting table never points to an index table.** It names songs by pack and folder, and
  charts by hash. One that is gone is
  unresolved ([ADR-0013](0013-api.md)). A test builds the index again and
  checks that no lasting table changed.
- **Files first, then the index.** If Grooverr stops in between, the next start reads the
  folders and corrects the index. A download that was running starts again.
- The index is updated from the files, never from what we meant to write. A long update is
  saved in small parts, so that others can write in between.
- Tables are `STRICT`, and foreign keys are on inside each group. Times are UTC in RFC 3339.
- **`site_answer` can be lost without harm.** It is a lasting table only because no file has it. An answer is JSON of the messages of the schema, and one that this
  version cannot read counts as not there. So a change of a message needs no migration.
- **What is wrong with the server itself,** such as a folder of players that cannot be read, is in the index table `server_problem`. It is
  empty after a start, and is filled again.
- **An activity has the user who alone may see it** (`owner`), if it changed one of their keys or logins. Else all can see it.
  It is worked out once, when it is written, from the access of the Get method.

### Access from the code

- **SQL is written by hand, in the module of its resource** ([ADR-0016](0016-code-structure.md)). There is no ORM, and no
  layer of repositories.
- **Two ways in: `db.read(...)` and `db.write(...)`.** Each runs one function in one transaction, outside the async
  threads. If the function fails, nothing of it is saved.
- **One connection writes, and four read.** Write-ahead logging is on, so a read does not wait for a write. The four are
  opened as read-only, so a write in `db.read` is an error.
- **A function with SQL gets the connection from its caller,** and never opens one or starts a transaction. So functions
  of several resources can be put together in one transaction.
- **A module writes only its own tables.** To change another resource, it calls a function of that module. It can read
  and join the tables of the resources before it.
- **`db.write` needs to know who writes,** as a `Caller`. Only the step that checks the access makes one
  ([ADR-0012](0012-users-and-rights.md#who-can-call-a-method)), so no call can write without that check. Work in the
  background says that it is the server. The Activity of a call is saved in the same transaction.
- **A method without side effects uses only `db.read`.**
- **No network, long work or files inside of `db.write`,** because all other writes wait for it.
- **Lists have SQL that is put together** from the filter and the order of the request. Values are always parameters, and
  names of columns come only from our own list.
- **Tests use a real database** in a temporary folder. There are no fakes for it.

## Alternatives considered

### An ORM, such as Diesel or SeaORM

- It makes a type for each table. But our types are the messages of the schema, so that is one more copy of each.

### `sqlx`

- See [ADR-0011](0011-rust.md). It checks fixed SQL when it compiles, but our lists are put together from a filter.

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
