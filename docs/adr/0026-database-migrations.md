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

### The index

- It has a version: a hash of `index.sql`, and a number that goes up when the code reads files in another way, such as
  with a new version of DeadSync's parser. If one of them differs, the index is made again.
- Until it is complete, no projection removes a song, and nothing counts as gone.

### A migration

- It is one SQL file. If SQL is not enough, a function in Rust runs with it, in the same transaction.
- **A breaking change is one migration.** To rename, split or drop needs no step between, because no old code runs.
- **After a release, it never changes.** A mistake is corrected with the next one. Before the first release there is only
  one, and it is edited freely.
- All are kept, so that every version can be updated to the newest at once.
- There is no way down. To go back is to put back the copy.

### At start

1. A database that is newer than the program: stop, and name the copy that fits.
2. Something to do: make a copy with `VACUUM INTO`, and keep the last three ([ADR-0018](0018-deployment.md#upgrades)).
3. Turn off foreign keys. With them on, to make a table again deletes the rows that point to it, with no error.
4. Run all migrations in one transaction, and check the foreign keys. If one fails, nothing has changed, and the program
   stops and says why.
5. Turn on foreign keys, and open the connections for the server.

The code for this is one function. A migration cannot leave out a step.

### Names of the API in the database

- Some lasting columns have text from the schema: the filter of a projection, paths, names of methods, and values of
  enums. To rename one of these in the schema also needs a migration.
- Enums are saved as their name and not their number, so that a person can read them.

### Tools

| Command or check               | Does                                                                                                            |
| ------------------------------ | --------------------------------------------------------------------------------------------------------------- |
| `mise run db:migration <name>` | Makes the next migration, with the right number and an example                                                  |
| `schema.sql`                   | All tables as they are after the last migration. It is generated, so a change of the database shows in the diff |
| `mise run db:release`          | Saves a database of this version with test data in `tests/databases/<version>.sql`, as text                     |
| `mise run check`: frozen       | Fails if a migration of the last release was edited or deleted, as `buf breaking` does for the API              |
| `mise run check`: up to date   | Fails if `schema.sql` is old, or two migrations have the same number                                            |
| Test: from each release        | Updates each saved database, starts the server, and compares all that the API gives with the saved answers      |
| Test: a failed migration       | The database is the same as before, and the copy is there                                                       |

- The saved databases have a row in every lasting table, all enum values, and filters that use each field and function.
  So a rename in the schema that was forgotten makes the test fail.
- The release task runs `db:release`, so nobody must remember it.

## Alternatives considered

### Migrations that also go down

- The copy already does this, and also brings back what was dropped. A way down is rarely tried, and is needed on the
  worst day.

### Say how the schema should be, and let a tool find the steps

- Such as [Atlas](https://atlasgo.io). Less to write. But from two schemas alone, nobody can see if a column was
  renamed, or dropped and another one added. So each step must still be checked, and it is one more program. `schema.sql` gives the same overview.

### Change in several releases, first add and then remove

- Needed when old and new code run at the same time. Here they do not.

### A resource as one JSON value in a column

- New fields need no migration. But a rename does, and it does not show in `schema.sql`.

## Consequences

- The first start after an update can take a while, if the index is made again. The page says so.
- To go back to an older version loses what was changed in the database since the update. Files are not affected.
- The database on disk is needed two times during an update.
