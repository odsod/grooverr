//! The database: one SQLite file with one connection that writes and a few that read (ADR-0021, ADR-0026).

use std::{
    fs::{self, File, OpenOptions, Permissions, TryLockError},
    ops::Deref,
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use anyhow::{Context, Result, bail};
use buffa::Enumeration;
use grooverr_core::{id::sha256, text::fold};
use grooverr_proto::v1::activity::change::Type;
use rusqlite::{Connection, OpenFlags, Transaction, TransactionBehavior, functions::FunctionFlags};
use rusqlite_migration::{M, Migrations};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::server::{
    caller::Caller,
    error::{self, Error},
    schema::Schema,
    time,
    work::blocking,
};

const INDEX: &str = include_str!("../../db/index.sql");
/// Goes up when the code reads files in another way, such as with a new version of DeadSync. Then the index is made again.
const INDEX_READER: u32 = 1;
/// A list of songs takes about 10 ms, so a few are enough for a home.
const READERS: usize = 4;
/// Copies from before an upgrade.
const KEPT_COPIES: usize = 3;
/// How long the activity is kept.
const ACTIVITY_LIFE: Duration = Duration::from_hours(365 * 24);

/// The database. A clone is the same database.
#[derive(Debug, Clone)]
pub struct Db {
    writer: Arc<tokio::sync::Mutex<Connection>>,
    readers: Arc<Mutex<Vec<Connection>>>,
    free_readers: Arc<Semaphore>,
    schema: Arc<Schema>,
    /// Another grooverr cannot open the database until this is closed.
    _lock: Arc<File>,
}

/// What a call changed, for the `Activity`.
#[derive(Debug, Default)]
pub struct Changes(Vec<Change>);

#[derive(Debug)]
struct Change {
    r#type: Type,
    resource: String,
    display_name: String,
    fields: Vec<String>,
}

impl Changes {
    /// A resource is new.
    pub fn create(&mut self, path: &str, display_name: &str) {
        self.add(Type::CREATE, path, display_name, Vec::new());
    }

    /// These fields of a resource have another value now. Without a field, nothing was changed.
    pub fn update(&mut self, path: &str, display_name: &str, fields: Vec<String>) {
        if !fields.is_empty() {
            self.add(Type::UPDATE, path, display_name, fields);
        }
    }

    /// A resource is gone.
    pub fn delete(&mut self, path: &str, display_name: &str) {
        self.add(Type::DELETE, path, display_name, Vec::new());
    }

    fn add(&mut self, r#type: Type, path: &str, display_name: &str, fields: Vec<String>) {
        self.0.push(Change {
            r#type,
            resource: path.to_owned(),
            display_name: display_name.to_owned(),
            fields,
        });
    }
}

impl Db {
    /// Opens the database in `config_dir`, and upgrades it if an older version made it.
    ///
    /// # Errors
    ///
    /// If another grooverr uses it, a newer version made it, or the upgrade fails. Then it is as before.
    pub fn open(config_dir: &Path, schema: Arc<Schema>) -> Result<Self> {
        fs::create_dir_all(config_dir)
            .with_context(|| format!("cannot make {}", config_dir.display()))?;
        let lock = lock(config_dir)?;
        let file = config_dir.join("grooverr.db");
        let writer =
            open_writer(&file).with_context(|| format!("cannot open {}", file.display()))?;
        let readers = (0..READERS)
            .map(|_| open_reader(&file))
            .collect::<Result<Vec<_>>>()?;
        Ok(Self {
            writer: Arc::new(tokio::sync::Mutex::new(writer)),
            readers: Arc::new(Mutex::new(readers)),
            free_readers: Arc::new(Semaphore::new(READERS)),
            schema,
            _lock: Arc::new(lock),
        })
    }

    /// Reads. All that `read` sees is from the same moment.
    ///
    /// # Errors
    ///
    /// The error of `read`, or `INTERNAL`.
    pub async fn read<T: Send + 'static>(
        &self,
        read: impl FnOnce(&Connection) -> Result<T, Error> + Send + 'static,
    ) -> Result<T, Error> {
        let permit = Arc::clone(&self.free_readers).acquire_owned().await;
        let permit = permit.map_err(|error| error::internal(&error))?;
        let reader = Reader::take(Arc::clone(&self.readers), permit);
        blocking(move || {
            let tx = reader.unchecked_transaction()?;
            read(&tx)
        })
        .await
    }

    /// Writes all or nothing, and adds the `Activity` of the caller.
    ///
    /// It also goes on when nobody waits for the answer any more, such as after a client went away.
    ///
    /// # Errors
    ///
    /// The error of `write`, or `INTERNAL`. Then nothing is changed.
    pub async fn write<T: Send + 'static>(
        &self,
        caller: &Caller,
        write: impl FnOnce(&Transaction<'_>, &mut Changes) -> Result<T, Error> + Send + 'static,
    ) -> Result<T, Error> {
        let mut writer = Arc::clone(&self.writer).lock_owned().await;
        let schema = Arc::clone(&self.schema);
        let caller = caller.clone();
        blocking(move || {
            let tx = writer.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let mut changes = Changes::default();
            let written = write(&tx, &mut changes)?;
            add_activity(&tx, &schema, &caller, &changes)?;
            tx.commit()?;
            Ok(written)
        })
        .await
    }
}

/// A connection that reads. It goes back when it is dropped, also after a panic.
struct Reader {
    conn: Option<Connection>,
    all: Arc<Mutex<Vec<Connection>>>,
    _permit: OwnedSemaphorePermit,
}

impl Reader {
    fn take(all: Arc<Mutex<Vec<Connection>>>, permit: OwnedSemaphorePermit) -> Self {
        let conn = all.lock().unwrap_or_else(PoisonError::into_inner).pop();
        Self {
            conn,
            all,
            _permit: permit,
        }
    }
}

impl Deref for Reader {
    type Target = Connection;

    fn deref(&self) -> &Connection {
        self.conn
            .as_ref()
            .expect("there are as many permits as connections")
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.all
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .extend(self.conn.take());
    }
}

/// Work in the background has no user, so it makes no Activity.
fn add_activity(
    tx: &Transaction<'_>,
    schema: &Schema,
    caller: &Caller,
    changes: &Changes,
) -> Result<(), Error> {
    let Some(user) = caller.signed_in() else {
        return Ok(());
    };
    // One private change is enough: the list of changes is not split.
    let owner = changes
        .0
        .iter()
        .find_map(|change| schema.only_visible_to(&change.resource));
    let now = time::now();
    tx.execute(
        "INSERT INTO activity (method, user, api_key, owner, create_time) VALUES (?, ?, ?, ?, ?)",
        (caller.method(), &user.user, caller.api_key(), owner, &now),
    )?;
    let activity = tx.last_insert_rowid();
    let mut insert = tx.prepare_cached(
        "INSERT INTO activity_change (activity, position, type, resource, display_name, fields) VALUES (?, ?, ?, ?, ?, ?)",
    )?;
    for (position, change) in (0_i64..).zip(&changes.0) {
        let fields =
            serde_json::to_string(&change.fields).map_err(|error| error::internal(&error))?;
        let r#type = change.r#type.proto_name();
        insert.execute((
            activity,
            position,
            r#type,
            &change.resource,
            &change.display_name,
            fields,
        ))?;
    }
    tx.execute(
        "DELETE FROM activity WHERE create_time < ?",
        [time::before_now(ACTIVITY_LIFE)],
    )?;
    Ok(())
}

/// Two programs with one database would undo what the other does.
fn lock(config_dir: &Path) -> Result<File> {
    let lock = File::create(config_dir.join("grooverr.lock")).with_context(|| {
        let user = rustix::process::getuid().as_raw();
        format!(
            "cannot write in {} as the user {user}",
            config_dir.display()
        )
    })?;
    match lock.try_lock() {
        Ok(()) => Ok(lock),
        Err(TryLockError::WouldBlock) => bail!(
            "another grooverr uses {}. Stop it first",
            config_dir.display()
        ),
        Err(TryLockError::Error(error)) => Err(error).context("cannot lock the database"),
    }
}

fn migrations() -> Migrations<'static> {
    Migrations::new(vec![
        M::up(include_str!("../../db/migrations/01-initial/up.sql")).foreign_key_check(),
    ])
}

/// Makes a file that only its owner can read, because it has the hashes of passwords. One that is there becomes so.
fn make_private(file: &Path) -> Result<()> {
    let mut options = OpenOptions::new();
    let made = options.append(true).create(true).mode(0o600).open(file);
    made.and_then(|made| made.set_permissions(Permissions::from_mode(0o600)))
        .with_context(|| format!("cannot make {} private", file.display()))
}

/// The steps of ADR-0026, in their order.
fn open_writer(file: &Path) -> Result<Connection> {
    // SQLite gives new files beside it, such as `-wal`, the same permissions. A crash can have left old ones.
    make_private(file)?;
    for end in ["-wal", "-shm"] {
        let mut beside = file.as_os_str().to_owned();
        beside.push(end);
        if Path::new(&beside).exists() {
            make_private(Path::new(&beside))?;
        }
    }
    let mut conn = Connection::open(file)?;
    add_functions(&conn)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    let migrations = migrations();
    let newest = i64::try_from(migrations_len())?;
    let version = conn.pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))?;
    if version > newest {
        let copy = copy_file(file, newest);
        bail!(
            "a newer grooverr made it (version {version}, this one knows {newest}). Use that one again, or put the copy {} \
             back",
            copy.display()
        );
    }
    if version > 0 && version < newest {
        copy(&conn, file, version)?;
    }
    // With them on, to make a table again would delete the rows that point to it, with no error.
    conn.pragma_update(None, "foreign_keys", false)?;
    migrations
        .to_latest(&mut conn)
        .context("the upgrade failed, and nothing was changed")?;
    make_index(&mut conn).context("cannot make the index")?;
    conn.pragma_update(None, "foreign_keys", true)?;
    conn.execute("DELETE FROM server_problem", [])?;
    Ok(conn)
}

/// The number of migrations, which is the newest version.
fn migrations_len() -> usize {
    1
}

fn open_reader(file: &Path) -> Result<Connection> {
    let conn = Connection::open_with_flags(
        file,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    add_functions(&conn)?;
    Ok(conn)
}

fn copy_file(file: &Path, version: i64) -> PathBuf {
    file.with_file_name(format!("grooverr-{version:04}.db"))
}

/// Its name has the version, so a program that starts again and again replaces the same copy.
fn copy(conn: &Connection, file: &Path, version: i64) -> Result<()> {
    let copy = copy_file(file, version);
    if copy.exists() {
        fs::remove_file(&copy)?;
    }
    let name = copy
        .to_str()
        .context("the folder of the settings must have a name in UTF-8")?;
    // SQLite writes into a file that is there, if it is empty.
    make_private(&copy)?;
    conn.execute("VACUUM INTO ?", [name])
        .context("cannot copy the database before the upgrade")?;
    let folder = file.parent().context("the database is in a folder")?;
    let mut copies = Vec::new();
    for entry in fs::read_dir(folder)? {
        let name = entry?.file_name();
        if name.to_string_lossy().starts_with("grooverr-") {
            copies.push(folder.join(name));
        }
    }
    copies.sort();
    for old in copies.iter().rev().skip(KEPT_COPIES) {
        fs::remove_file(old)?;
    }
    Ok(())
}

/// Drops all tables that are not lasting and makes them again, if `index.sql` or the reader has changed.
fn make_index(conn: &mut Connection) -> Result<()> {
    let version = format!("{INDEX_READER}-{}", sha256(INDEX.as_bytes()));
    let sql = "SELECT EXISTS (SELECT 1 FROM sqlite_schema WHERE name = 'index_version')";
    if conn.query_row(sql, [], |row| row.get(0))? {
        let old = conn.query_row("SELECT version FROM index_version", [], |row| {
            row.get::<_, String>(0)
        })?;
        if old == version {
            return Ok(());
        }
    }
    let mut lasting = Connection::open_in_memory()?;
    migrations().to_latest(&mut lasting)?;
    let lasting = tables(&lasting)?;
    let tx = conn.transaction()?;
    // A virtual table comes first, and takes its own tables with it. So look again after each one.
    while let Some(table) = tables(&tx)?
        .into_iter()
        .find(|table| !lasting.contains(table))
    {
        tx.execute_batch(&format!("DROP TABLE \"{table}\""))?;
    }
    tx.execute_batch(INDEX)?;
    tx.execute_batch("CREATE TABLE index_version (version TEXT NOT NULL) STRICT")?;
    tx.execute("INSERT INTO index_version VALUES (?)", [version])?;
    tx.commit()?;
    Ok(())
}

fn tables(conn: &Connection) -> rusqlite::Result<Vec<String>> {
    let sql = "SELECT name FROM sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite_%'
        ORDER BY sql LIKE 'CREATE VIRTUAL%' DESC, name";
    conn.prepare(sql)?
        .query_map([], |row| row.get(0))?
        .collect()
}

/// Our own functions for SQL:
///
/// - `has_words(text, words)`: each word is the start of one in the text, as in FTS5. For short lists, such as packs.
/// - `shuffle(id, seed)`: a number that looks random, and is the same for the same seed. For `order_by: "random"`.
fn add_functions(conn: &Connection) -> rusqlite::Result<()> {
    let flags = FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC;
    conn.create_scalar_function("has_words", 2, flags, |values| {
        let (text, words) = (
            fold(values.get_raw(0).as_str()?),
            fold(values.get_raw(1).as_str()?),
        );
        let found = |word: &str| words_of(&text).any(|other| other.starts_with(word));
        Ok(words_of(&words).all(found))
    })?;
    conn.create_scalar_function("shuffle", 2, flags, |values| {
        let (id, seed) = (values.get::<i64>(0)?, values.get::<i64>(1)?);
        // SplitMix64: https://prng.di.unimi.it/splitmix64.c
        let mut mixed = id
            .cast_unsigned()
            .wrapping_add(seed.cast_unsigned().wrapping_mul(0x9e37_79b9_7f4a_7c15));
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        Ok((mixed ^ (mixed >> 31)).cast_signed())
    })
}

fn words_of(text: &str) -> impl Iterator<Item = &str> {
    text.split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(folder: &Path) -> Result<Db> {
        Db::open(folder, Arc::new(Schema::load().unwrap()))
    }

    #[test]
    fn migrations_are_right() {
        migrations().validate().unwrap();
        assert_eq!(migrations_len(), 1);
    }

    #[test]
    fn a_second_program_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let first = open(folder.path()).unwrap();
        let error = open(folder.path()).unwrap_err().to_string();
        assert!(error.contains("another grooverr"), "{error}");
        drop(first);
        open(folder.path()).unwrap();
    }

    #[test]
    fn a_newer_database_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        drop(open(folder.path()).unwrap());
        let conn = Connection::open(folder.path().join("grooverr.db")).unwrap();
        conn.pragma_update(None, "user_version", 99).unwrap();
        drop(conn);
        let error = format!("{:#}", open(folder.path()).unwrap_err());
        assert!(
            error.contains("a newer grooverr") && error.contains("grooverr-0001.db"),
            "{error}"
        );
    }

    #[test]
    fn only_the_owner_can_read_the_database() {
        let folder = tempfile::tempdir().unwrap();
        let path = |name: &str| folder.path().join(name);
        let modes = |names: &[&str]| {
            let mode = |name| fs::metadata(path(name)).unwrap().permissions().mode() & 0o777;
            names.iter().copied().map(mode).collect::<Vec<_>>()
        };
        let all = ["grooverr.db", "grooverr.db-wal", "grooverr.db-shm"];
        let before = modes(&["."]);
        let first = open(folder.path()).unwrap();
        assert_eq!(modes(&all), [0o600; 3]);
        // As an older version and a crash left them.
        let left = all.map(|name| (name, fs::read(path(name)).unwrap()));
        drop(first);
        for (name, content) in left {
            fs::write(path(name), content).unwrap();
            fs::set_permissions(path(name), Permissions::from_mode(0o644)).unwrap();
        }
        let _second = open(folder.path()).unwrap();
        assert_eq!(modes(&all), [0o600; 3]);
        assert_eq!(modes(&["."]), before);

        let conn = Connection::open(path("grooverr.db")).unwrap();
        copy(&conn, &path("grooverr.db"), 1).unwrap();
        assert_eq!(modes(&["grooverr-0001.db"]), [0o600]);
    }

    #[test]
    fn index_is_made_again() {
        let folder = tempfile::tempdir().unwrap();
        drop(open(folder.path()).unwrap());
        let conn = Connection::open(folder.path().join("grooverr.db")).unwrap();
        conn.execute_batch(
            "UPDATE index_version SET version = 'old';
            CREATE TABLE of_an_older_index (id INTEGER);
            INSERT INTO server_problem VALUES ('a', '[]');
            INSERT INTO library VALUES ('libraries/a', '/a', '2026-12-01T00:00:00.000Z');",
        )
        .unwrap();
        drop(conn);
        drop(open(folder.path()).unwrap());
        let conn = Connection::open(folder.path().join("grooverr.db")).unwrap();
        let count = |table| {
            let sql = format!("SELECT count(*) FROM sqlite_schema WHERE name = '{table}'");
            conn.query_row(&sql, [], |row| row.get::<_, i64>(0))
                .unwrap()
        };
        assert_eq!(
            (
                count("of_an_older_index"),
                count("song_text"),
                count("library")
            ),
            (0, 1, 1)
        );
        let kept = conn
            .query_row("SELECT path FROM library", [], |row| {
                row.get::<_, String>(0)
            })
            .unwrap();
        assert_eq!(kept, "libraries/a");
    }

    #[tokio::test]
    async fn activity_older_than_a_year_is_removed() {
        let folder = tempfile::tempdir().unwrap();
        let db = open(folder.path()).unwrap();
        let mut conn = Connection::open(folder.path().join("grooverr.db")).unwrap();
        let tx = conn.transaction().unwrap();
        let schema = Schema::load().unwrap();
        let caller = Caller::user(
            "CreatePlaylist".to_owned(),
            crate::server::caller::SignedIn {
                user: "users/alice".to_owned(),
                role: grooverr_proto::v1::Role::MEMBER,
                player: None,
                login: None,
            },
        );
        let mut old = Changes::default();
        old.create("playlists/old", "Old");
        add_activity(&tx, &schema, &caller, &old).unwrap();
        tx.execute(
            "UPDATE activity SET create_time = '1970-01-01T00:00:00.000Z'",
            [],
        )
        .unwrap();
        let mut kept = Changes::default();
        kept.create("playlists/kept", "Kept");
        add_activity(&tx, &schema, &caller, &kept).unwrap();
        let activities = tx
            .query_row("SELECT count(*) FROM activity", [], |row| {
                row.get::<_, i64>(0)
            })
            .unwrap();
        let changes = tx
            .query_row("SELECT count(*) FROM activity_change", [], |row| {
                row.get::<_, i64>(0)
            })
            .unwrap();
        let resource = tx
            .query_row("SELECT resource FROM activity_change", [], |row| {
                row.get::<_, String>(0)
            })
            .unwrap();
        assert_eq!(
            (activities, changes, resource.as_str()),
            (1, 1, "playlists/kept")
        );
        drop(db);
    }

    #[tokio::test]
    async fn a_panic_does_not_lose_a_connection() {
        let folder = tempfile::tempdir().unwrap();
        let db = open(folder.path()).unwrap();
        for _ in 0..=READERS {
            db.read(|_| -> Result<(), Error> { panic!("on purpose") })
                .await
                .unwrap_err();
        }
        db.write(&Caller::server(), |_, _| -> Result<(), Error> {
            panic!("on purpose")
        })
        .await
        .unwrap_err();
        db.read(|_| Ok(())).await.unwrap();
        db.write(&Caller::server(), |_, _| Ok(())).await.unwrap();
    }
}
