# ADR-0026: Database migrations

## Status

Proposed

## Date

2026-12-28

## Context

- Users update when they want, and can skip versions. Nobody is there to help when an upgrade fails at start.
- The database has users, keys, projections and choices that are nowhere else ([ADR-0021](0021-database-model.md)).
- Only one program uses the database, and it is stopped during an update. So old and new code never use it at the same
  time, as they do in [crates.io](../research/crates-io.md).
- SQLite can rename, add and drop a column. For any other change, a table must be
  [made again](https://www.sqlite.org/lang_altertable.html#otheralter), and this is easy to do wrong
  ([research](../research/sqlite.md#migrations)).

## Decision

**What can be read from the files is made again. What cannot is changed in numbered steps, which only go forward.**

| Tables      | Defined in                    | A change                                                        |
| ----------- | ----------------------------- | --------------------------------------------------------------- |
| **Index**   | `index.sql`                   | Edit the file. The tables are dropped and filled from the files |
| **Lasting** | `migrations/<number>-<name>/` | Add a migration                                                 |

So before a new lasting table, ask if a file can hold it. Most changes then need no migration.

### Where the files are

```
crates/grooverr/
├── db/
│   ├── migrations/
│   │   └── 01-initial/up.sql   the lasting tables, one folder for each migration
│   └── index.sql               the index tables
├── src/
│   ├── server/database.rs      opens and upgrades the database, and the migrations that need Rust
│   └── song.rs, ...            the queries of each resource
└── tests/databases/1.sql       a saved database of each released migration
```

- They are in the crate of the program, because it is the only one that uses the database. They are built into the program.
- The tables are in one place and not beside each resource, because migrations have one order for the whole database.

### The index

- It has a version: a hash of `index.sql`, and a number that goes up when the code reads files in another way, such as
  with a new version of DeadSync's parser. If one of them differs, the index is made again.
- Until it is complete, no projection removes a song, and nothing counts as gone.

### A migration

- It is one SQL file. If SQL is not enough, a function in Rust runs with it, in the same transaction.
- **A breaking change is one migration.** To rename, split or drop needs no step between, because no old code runs.
- **While the project is unstable, there is only one, and it is edited freely.** [What fits is carried over](#while-the-project-is-unstable).
  The project is unstable until its owner says otherwise and takes the notice out of the README.
- **After that, a released migration never changes.** A mistake is corrected with the next one.
- All are kept, so that every version can be updated to the newest at once. Their order is the list in `database.rs`.
- If a table moves from the index to the lasting ones, its migration drops the old one first, because it has the same name.
- There is no way down. To go back is to put back the copy.

### While the project is unstable

**A changed table must not cost the users, keys and projections, and must leave no old code behind.**

- At start, Grooverr compares the tables in the database with those of `up.sql`. If one differs, it makes the copy from
  [the start](#at-start), makes all lasting tables again, and fills them from the copy.
- **What has the same name is carried over:** each table and column that both have. A new column gets its default.
- **What does not fit is left out and named** in the log, with the table and the reason. A table is carried over as a whole or not at all, so no half
  of it is there.
- **A change that would lose something of worth,** such as a new name for a column, has a step in the same change. The step is deleted when it has
  run, because there is only one server to care for.
- Songs, playlists, hearts and scores are read from the files, as always.
- All of it is one transaction. If it fails, the old database stays, and the program says why.

### At start

1. Lock the file `/config/grooverr.lock`. If another Grooverr has it, stop and say so.
2. A database that is newer than the program: stop, and name the copy that fits.
3. Something to do: make a copy with `VACUUM INTO`. Its name has the version of the database, so a program that starts
   again and again replaces the same copy, and never pushes out the older ones. The last three versions are kept.
4. Turn off foreign keys. With them on, to make a table again deletes the rows that point to it, with no error.
5. Run all migrations in one transaction, and check the foreign keys. If one fails, nothing has changed, and the program
   stops and says why.
6. Turn on foreign keys, and open the connections for the server.

The code for this is one function. A migration cannot leave out a step.

### In a container

- **The migrations are in the program,** and so in the image. A new image upgrades the database in `/config` at its first
  start. There is no command to run and no second container.
- A stop in the middle, also a hard one, undoes the transaction. The next start does it again.
- The server answers when the migrations are done. The index is filled after that, in the background, so a health check does
  not wait for it.
- **To go back,** set the old image tag and put the copy back with `grooverr restore <copy>`, such as with
  `docker compose run --rm`. The log of the old version, which refuses to start, shows this command. It is a command
  because a copy by hand can leave the `-wal` file of the other database, which can corrupt it.

### Names of the API in the database

- Some lasting columns have text from the schema: the filter of a projection, paths, names of methods, and values of
  enums. To rename one of these in the schema also needs a migration.
- Enums are saved as their name and not their number, so that a person can read them.

### Tests

| Test            | Proves                                                                                                              |
| --------------- | ------------------------------------------------------------------------------------------------------------------- |
| An upgrade      | The rows are still there, the copy has the old version, and `restore` brings it back                                |
| One that fails  | The database is the same as before, and the copy is there                                                           |
| Saved databases | Each upgrades to the newest, each row is there, each filter still works, and the tables are those of a new database |

- The first two run with a second migration that only the test has.
- **When the project is stable, each released migration has a saved database** in `tests/databases/<number>.sql`, as text. It has a row in
  every lasting table, all enum values, and filters that use each field and function. So a rename in the schema that was
  forgotten makes the test fail, and also an edit of a migration that was released.

## Alternatives considered

### Migrations that also go down

- The copy already does this, and also brings back what was dropped. A way down is rarely tried, and is needed on the
  worst day.

### Say how the schema should be, and let a tool find the steps

- Such as [Atlas](https://atlasgo.io). Less to write. But from two schemas alone, nobody can see if a column was
  renamed, or dropped and another one added. So each step must still be checked, and it is one more program.

### Change in several releases, first add and then remove

- Needed when old and new code run at the same time. Here they do not.

### A generated file with all tables, and commands that make migrations

- Useful after many migrations. With one, `up.sql` and `index.sql` say the same. It can be added at any time.

### A resource as one JSON value in a column

- New fields need no migration. But a rename does, and it does not show in the tables.
- Two things are JSON, because they are made again and never kept: the statistics of a chart, and `problems`. If the message changes,
  a migration of a lasting table empties its `problems`.

## Consequences

- The first start after an update can take a while, if the index is made again. The page says so.
- To go back to an older version loses what was changed in the database since the update. Files are not affected.
- The database on disk is needed two times during an update.
