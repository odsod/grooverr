# SQLite

- Site: https://www.sqlite.org. Read 2026-12-28:
  [How to corrupt a database](https://www.sqlite.org/howtocorrupt.html) and
  [VACUUM](https://www.sqlite.org/lang_vacuum.html).

## Backup

- A normal copy of the file during a write can mix old and new content, and be corrupt.
- Safe on a live database: `VACUUM INTO '<file>'`, the backup API (also `.backup` in the
  command line tool), and `sqlite3_rsync`.
- A normal copy is safe when nothing writes. The `-wal` or `-journal` file belongs to it.

## Network disks

- File locks are often wrong on network file systems, "NFS in particular". This can
  corrupt a database that two processes use.
