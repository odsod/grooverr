---
date: 2026-12-28
sources:
  - https://www.sqlite.org/howtocorrupt.html
  - https://www.sqlite.org/lang_vacuum.html
  - https://www.sqlite.org/lang_altertable.html
---

# SQLite

- Site: https://www.sqlite.org. Read 2026-12-28:
  [How to corrupt a database](https://www.sqlite.org/howtocorrupt.html) and
  [VACUUM](https://www.sqlite.org/lang_vacuum.html).
- Full-text search is in [sqlite-search.md](sqlite-search.md).

## Backup

- A normal copy of the file during a write can mix old and new content, and be corrupt.
- Safe on a live database: `VACUUM INTO '<file>'`, the backup API (also `.backup` in the
  command line tool), and `sqlite3_rsync`.
- A normal copy is safe when nothing writes. The `-wal` or `-journal` file belongs to it.

## Network disks

- File locks are often wrong on network file systems, "NFS in particular". This can
  corrupt a database that two processes use.

## From Rust

Tried on 2026-12-28 with a small program: `rusqlite` 0.43 with its own SQLite, `tokio`, one connection that writes and
four that read, on a local disk. The rows were much
smaller than real songs.

- 10,000 rows in one transaction took 37 ms.
- A read during a write of 500 ms took 1 ms, and gave what was there before the write.
- 200 reads at the same time took 4 ms together.
- An error in the middle of a write left nothing behind. A write on a connection that is opened as read-only is an error.
- `rusqlite_migration` 2.9.0 needs `rusqlite` 0.43. With 0.44, the newest, the build fails, because only one version of
  SQLite can be in a program.

## Migrations

Tried on 2026-12-28 with `rusqlite_migration` 2.9.0 and a small database in memory.

- **To make a table again with foreign keys on can delete data.** The steps were: new table, copy, drop the old one,
  rename. The rows of another table with `ON DELETE CASCADE` were gone, and the result was a success. The check of foreign
  keys at the end finds nothing, because no wrong link is left. With foreign keys off, all rows stayed.
- SQLite says the same: turn them off first, and check them before the end
  ([ALTER TABLE](https://www.sqlite.org/lang_altertable.html#otheralter)).
- The crate runs all open migrations in one transaction: when the third failed, the first two were undone too.
- It refuses a database that is newer than the program.
- A function in Rust can run as a part of a migration.
- `foreign_key_check()` on a migration finds rows that point to nothing, and then it fails.

Sonarr has 233 migrations, and 44 test files for them (counted on 2026-12-28). A test puts old rows in, runs the migration, and reads them
again.
