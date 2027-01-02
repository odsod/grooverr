//! The database: one SQLite file with one connection that writes and a few that read (ADR-0021, ADR-0026).

use std::{
    collections::HashSet,
    fs::{self, File, OpenOptions, Permissions, TryLockError},
    io,
    ops::Deref,
    os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use anyhow::{Context, Result, bail};
use buffa::Enumeration;
use grooverr_core::{
    id::{from_name_alone, sha256},
    search::{Question, spellings},
    text::fold,
};
use grooverr_proto::v1::activity::change::Type;
use rusqlite::{
    Connection, OpenFlags, Transaction, TransactionBehavior,
    functions::{self, FunctionFlags},
};
use rusqlite_migration::{M, Migrations};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::server::{
    caller::Caller,
    error::{self, Error},
    schema::Schema,
    time,
    work::blocking,
};

/// The lasting tables, in steps. The number of a step is its place here, and that of the last one is the version of the database.
const MIGRATIONS: &[M<'static>] =
    &[M::up(include_str!("../../db/migrations/01-initial/up.sql")).foreign_key_check()];
const INDEX: &str = include_str!("../../db/index.sql");
/// Goes up when the code reads files in another way, such as with a new version of DeadSync. Then the index is made again.
const INDEX_READER: u32 = 5;
/// A list of songs takes about 10 ms, so a few are enough for a home.
const READERS: usize = 4;
/// Copies from before an upgrade.
const KEPT_COPIES: usize = 3;
/// How long the activity is kept.
const ACTIVITY_LIFE: Duration = Duration::from_hours(365 * 24);

/// The database. A clone is the same database.
#[derive(Debug, Clone)]
pub struct Db {
    /// They close before the writer, because the last one that closes puts `-wal` into the database, and a reader cannot.
    readers: Arc<Mutex<Vec<Connection>>>,
    writer: Arc<tokio::sync::Mutex<Connection>>,
    free_readers: Arc<Semaphore>,
    schema: Arc<Schema>,
    /// Another Grooverr cannot open the database until this is closed.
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
    /// If another Grooverr uses it, a newer version made it, or the upgrade fails. Then it is as before.
    pub fn open(config_dir: &Path, schema: Arc<Schema>) -> Result<Self> {
        fs::create_dir_all(config_dir)
            .with_context(|| format!("cannot make {}", config_dir.display()))?;
        let lock = lock(config_dir)?;
        let file = config_dir.join("grooverr.db");
        let writer = open_writer(&file, MIGRATIONS)
            .with_context(|| format!("cannot open {}", file.display()))?;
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
        let owner = fs::metadata(config_dir).map(|about| about.uid().to_string());
        format!(
            "cannot write in {} as the user {user}. It belongs to the user {}",
            config_dir.display(),
            owner.as_deref().unwrap_or("that nobody knows")
        )
    })?;
    match lock.try_lock() {
        Ok(()) => Ok(lock),
        Err(TryLockError::WouldBlock) => bail!(
            "another Grooverr uses {}. Stop it first",
            config_dir.display()
        ),
        Err(TryLockError::Error(error)) => Err(error).context("cannot lock the database"),
    }
}

/// Puts a copy from before an upgrade in the place of the database, and keeps the copy. What was changed since then is lost.
///
/// A name without a folder is one in `config_dir`.
///
/// # Errors
///
/// If Grooverr runs, or this version cannot use the copy. Then the database is as before.
pub fn restore(config_dir: &Path, copy: &Path) -> Result<()> {
    let _lock = lock(config_dir)?;
    let copy = config_dir.join(copy);
    let file = config_dir.join("grooverr.db");
    let new = config_dir.join("grooverr.db.new");
    put_back(&copy, &new, &file, MIGRATIONS).with_context(|| {
        // It can be there or not. The error to show is the first one.
        let _ = fs::remove_file(&new);
        format!("cannot put {} back", copy.display())
    })
}

fn put_back(copy: &Path, new: &Path, file: &Path, migrations: &[M<'_>]) -> Result<()> {
    if new.exists() {
        fs::remove_file(new)?;
    }
    make_private(new)?;
    io::copy(
        &mut File::open(copy)?,
        &mut OpenOptions::new().write(true).open(new)?,
    )?;
    let conn = Connection::open(new)?;
    let version = version_of(&conn).context("it is not a database")?;
    if version == 0 || version > migrations.len() {
        bail!(
            "it has the version {version}, and this Grooverr knows 1 to {}",
            migrations.len()
        );
    }
    conn.close().map_err(|(_, error)| error)?;
    File::open(new)?.sync_all()?;
    // They are of the other database, and would break this one.
    for beside in beside(file) {
        if beside.exists() {
            fs::remove_file(beside)?;
        }
    }
    fs::rename(new, file)?;
    Ok(())
}

/// The files that SQLite makes beside a database.
fn beside(file: &Path) -> [PathBuf; 2] {
    ["-wal", "-shm"].map(|end| {
        let mut beside = file.as_os_str().to_owned();
        beside.push(end);
        beside.into()
    })
}

/// The number of migrations that it has. 0 is a new one.
fn version_of(conn: &Connection) -> rusqlite::Result<usize> {
    conn.pragma_query_value(None, "user_version", |row| {
        Ok(row.get::<_, u32>(0)? as usize)
    })
}

/// Makes a file that only its owner can read, because it has the hashes of passwords. One that is there becomes so.
fn make_private(file: &Path) -> Result<()> {
    let mut options = OpenOptions::new();
    let made = options.append(true).create(true).mode(0o600).open(file);
    made.and_then(|made| made.set_permissions(Permissions::from_mode(0o600)))
        .with_context(|| format!("cannot make {} private", file.display()))
}

/// The steps of ADR-0026, in their order.
fn open_writer(file: &Path, migrations: &[M<'_>]) -> Result<Connection> {
    // SQLite gives new files beside it, such as `-wal`, the same permissions. A crash can have left old ones.
    make_private(file)?;
    for beside in beside(file) {
        if beside.exists() {
            make_private(&beside)?;
        }
    }
    let mut conn = Connection::open(file)?;
    add_functions(&conn)?;
    conn.pragma_update(None, "journal_mode", "WAL")?;
    let newest = migrations.len();
    let version = version_of(&conn)?;
    if version > newest {
        let mut copies = (1..=newest).rev().map(|version| copy_file(file, version));
        let go_back = copies.find(|copy| copy.exists()).map_or_else(
            || "There is no copy that this one can use".to_owned(),
            |copy| {
                format!(
                    "Or go back to the copy from before the upgrade, and lose what was changed since: `grooverr restore {}`, with `GROOVERR_CONFIG_DIR={}`",
                    copy.display(),
                    file.parent().unwrap_or(file).display()
                )
            },
        );
        bail!(
            "a newer Grooverr made it (version {version}, this one knows {newest}). Use that one again. {go_back}"
        );
    }
    if version > 0 && version < newest {
        copy(&conn, file, version)?;
    }
    // With them on, to make a table again would delete the rows that point to it, with no error.
    conn.pragma_update(None, "foreign_keys", false)?;
    Migrations::from_slice(migrations)
        .to_latest(&mut conn)
        .context("the upgrade failed, and nothing was changed")?;
    if version == newest && !has_newest_tables(&conn, migrations)? {
        copy(&conn, file, version)?;
        carry_over(&mut conn, &copy_file(file, version), migrations)
            .context("the tables have changed, and the data cannot be carried over")?;
    }
    make_index(&mut conn, migrations).context("cannot make the index")?;
    conn.pragma_update(None, "foreign_keys", true)?;
    conn.execute("DELETE FROM server_problem", [])?;
    Ok(conn)
}

/// Opens the database for one change by a command, also while the server runs. SQLite lets one of them write at a time, and the
/// server reads what it needs for each call again.
///
/// # Errors
///
/// If there is no database, or it has another version. A command never makes or upgrades one, because the server could not go on.
pub fn open_beside(config_dir: &Path) -> Result<Connection> {
    let file = config_dir.join("grooverr.db");
    if !file.exists() {
        bail!(
            "there is no database in {}. `GROOVERR_CONFIG_DIR` says where it is",
            config_dir.display()
        );
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(&file, flags)
        .with_context(|| format!("cannot open {}", file.display()))?;
    let version = version_of(&conn).with_context(|| format!("cannot read {}", file.display()))?;
    if version != MIGRATIONS.len() {
        bail!(
            "the database has the version {version}, and this Grooverr has {}. Use the program that the server runs",
            MIGRATIONS.len()
        );
    }
    add_functions(&conn)?;
    Ok(conn)
}

fn open_reader(file: &Path) -> Result<Connection> {
    let conn = Connection::open_with_flags(
        file,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    add_functions(&conn)?;
    Ok(conn)
}

fn copy_file(file: &Path, version: usize) -> PathBuf {
    file.with_file_name(format!("grooverr-{version:04}.db"))
}

/// Its name has the version, so a program that starts again and again replaces the same copy.
fn copy(conn: &Connection, file: &Path, version: usize) -> Result<()> {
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

/// The lasting tables in an empty database, as this version wants them.
fn newest_tables(migrations: &[M<'_>]) -> Result<Connection> {
    let mut newest = Connection::open_in_memory()?;
    Migrations::from_slice(migrations).to_latest(&mut newest)?;
    Ok(newest)
}

/// Says if each lasting table and its indexes are written in the same way as in the migrations. A released migration never
/// changes, so this is only of use while the project is unstable (ADR-0026).
fn has_newest_tables(conn: &Connection, migrations: &[M<'_>]) -> Result<bool> {
    let sql = "SELECT sql FROM sqlite_schema WHERE sql IS NOT NULL";
    let all = |conn: &Connection| -> rusqlite::Result<HashSet<String>> {
        conn.prepare(sql)?
            .query_map([], |row| row.get(0))?
            .collect()
    };
    Ok(all(&newest_tables(migrations)?)?.is_subset(&all(conn)?))
}

/// Makes the lasting tables again, and fills them from the copy: each table and column that both have. A table that does not fit
/// stays empty, and the log says so.
fn carry_over(conn: &mut Connection, copy: &Path, migrations: &[M<'_>]) -> Result<()> {
    let copy = copy
        .to_str()
        .context("the copy must have a name in UTF-8")?;
    let newest = newest_tables(migrations)?;
    conn.execute("ATTACH ? AS old", [copy])?;
    let tx = conn.transaction()?;
    // An index table can have the name of a new lasting one. So `make_index` makes all of them again.
    tx.execute_batch("DROP TABLE IF EXISTS index_version")?;
    for table in tables(&newest)? {
        tx.execute_batch(&format!("DROP TABLE IF EXISTS main.\"{table}\""))?;
    }
    // In their order, so a table comes after those that it points to.
    let sql =
        "SELECT type, name, sql FROM sqlite_schema WHERE name NOT LIKE 'sqlite_%' ORDER BY rowid";
    let mut parts = newest.prepare(sql)?;
    let mut parts = parts.query([])?;
    while let Some(part) = parts.next()? {
        tx.execute_batch(&part.get::<_, String>("sql")?)?;
        if part.get::<_, String>("type")? == "table" {
            fill(&tx, &part.get::<_, String>("name")?)?;
        }
    }
    tx.commit()?;
    conn.execute("DETACH old", [])?;
    Ok(())
}

/// Fills one table from the one with the same name in `old`.
fn fill(tx: &Transaction<'_>, table: &str) -> Result<()> {
    let columns = |database: &str| -> rusqlite::Result<Vec<String>> {
        // It leaves out the columns that SQLite fills itself.
        tx.prepare("SELECT name FROM pragma_table_info(?, ?)")?
            .query_map([table, database], |row| row.get(0))?
            .collect()
    };
    let (new, old) = (columns("main")?, columns("old")?);
    let (kept, gone): (Vec<_>, Vec<_>) = old.into_iter().partition(|column| new.contains(column));
    if !gone.is_empty() {
        tracing::warn!(
            table,
            columns = gone.join(", "),
            "not carried over, because the new database does not have them"
        );
    }
    if kept.is_empty() {
        return Ok(());
    }
    let kept = format!("\"{}\"", kept.join("\", \""));
    let filled = tx.execute(
        &format!("INSERT INTO main.\"{table}\" ({kept}) SELECT {kept} FROM old.\"{table}\""),
        [],
    );
    if let Err(error) = filled {
        tracing::warn!(table, %error, "the table stays empty, because its rows do not fit the new one");
        return Ok(());
    }
    let sql = "SELECT count(*) FROM pragma_foreign_key_check(?)";
    if tx.query_row(sql, [table], |row| row.get::<_, i64>(0))? > 0 {
        tracing::warn!(
            table,
            "the table stays empty, because it points to rows that are gone"
        );
        tx.execute(&format!("DELETE FROM main.\"{table}\""), [])?;
    }
    Ok(())
}

/// Drops all tables that are not lasting and makes them again, if `index.sql` or the reader has changed.
fn make_index(conn: &mut Connection, migrations: &[M<'_>]) -> Result<()> {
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
    let lasting = tables(&newest_tables(migrations)?)?;
    let tx = conn.transaction()?;
    for view in names(&tx, "view")? {
        tx.execute_batch(&format!("DROP VIEW \"{view}\""))?;
    }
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
    names(conn, "table")
}

fn names(conn: &Connection, kind: &str) -> rusqlite::Result<Vec<String>> {
    let sql = "SELECT name FROM sqlite_schema WHERE type = ? AND name NOT LIKE 'sqlite_%'
        ORDER BY sql LIKE 'CREATE VIRTUAL%' DESC, name";
    conn.prepare(sql)?
        .query_map([kind], |row| row.get(0))?
        .collect()
}

/// Our own functions for SQL:
///
/// - `spellings(text)`, `fts5_question(words)`, `fits(text, words)` and `fit_rank(name, words)`: how `search()` reads text (ADR-0055).
/// - `fold(text)`: the text without capitals and accents, as in filters.
/// - `name_slug(text)`: the ID of a thing known by its name alone (ADR-0037).
/// - `shuffle(id, seed)`: a number that looks random, and is the same for the same seed. For `order_by: "random"`.
fn add_functions(conn: &Connection) -> rusqlite::Result<()> {
    let flags = FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC;
    conn.create_scalar_function("spellings", 1, flags, |values| {
        Ok(spellings(values.get_raw(0).as_str()?))
    })?;
    conn.create_scalar_function("fts5_question", 1, flags, |values| {
        Ok(Question::new(values.get_raw(0).as_str()?).to_fts5())
    })?;
    conn.create_scalar_function("fits", 2, flags, |values| {
        Ok(question(values)?.fits(values.get_raw(0).as_str()?))
    })?;
    conn.create_scalar_function("fit_rank", 2, flags, |values| {
        let name = values.get::<Option<String>>(0)?;
        Ok(question(values)?.rank(&name.unwrap_or_default()))
    })?;
    conn.create_scalar_function("fold", 1, flags, |values| {
        let text = values.get_raw(0).as_str()?;
        Ok(fold(text))
    })?;
    conn.create_scalar_function("name_slug", 1, flags, |values| {
        let text = values.get_raw(0).as_str()?;
        Ok(from_name_alone(text))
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

/// The question in the second value. SQLite keeps it for all rows.
fn question(values: &functions::Context<'_>) -> rusqlite::Result<Arc<Question>> {
    values.get_or_create_aux(1, |words| words.as_str().map(Question::new))
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    fn open(folder: &Path) -> Result<Db> {
        Db::open(folder, Arc::new(Schema::load().unwrap()))
    }

    #[test]
    fn migrations_are_right() {
        Migrations::from_slice(MIGRATIONS).validate().unwrap();
    }

    /// A database of the version before, with a user, and the migrations with one more.
    fn before_an_upgrade(sql: &'static str) -> (TempDir, PathBuf, Vec<M<'static>>) {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("grooverr.db");
        let conn = open_writer(&file, MIGRATIONS).unwrap();
        conn.execute_batch(
            "INSERT INTO user (path, role, create_time, update_time, access_update_time)
                VALUES ('users/ann', 'ADMIN', '', '', '');
            INSERT INTO api_key (path, user, display_name, role, secret_hash, create_time)
                VALUES ('users/ann/apiKeys/1', 'users/ann', 'Key', 'ADMIN', 'hash', '');",
        )
        .unwrap();
        let mut migrations = MIGRATIONS.to_vec();
        migrations.push(M::up(sql).foreign_key_check());
        (folder, file, migrations)
    }

    /// The version, the columns of the users, and how many users and keys there are.
    fn state_of(conn: &Connection) -> (usize, String, i64, i64) {
        let text = |sql| conn.query_row(sql, [], |row| row.get(0)).unwrap();
        let count = |sql| conn.query_row(sql, [], |row| row.get(0)).unwrap();
        (
            version_of(conn).unwrap(),
            text("SELECT group_concat(name) FROM pragma_table_info('user')"),
            count("SELECT count(*) FROM user WHERE path = 'users/ann'"),
            count("SELECT count(*) FROM api_key"),
        )
    }

    #[test]
    fn an_upgrade_keeps_the_data_and_its_copy_can_be_put_back() {
        // The table is made again, which is the step that can delete the keys with no error.
        let (folder, file, newer) = before_an_upgrade(
            "CREATE TABLE new_user (path TEXT NOT NULL PRIMARY KEY, nickname TEXT) STRICT;
            INSERT INTO new_user (path) SELECT path FROM user;
            DROP TABLE user;
            ALTER TABLE new_user RENAME TO user;",
        );
        let old = state_of(&Connection::open(&file).unwrap());
        assert_eq!((old.0, old.2, old.3), (MIGRATIONS.len(), 1, 1));
        let new = (old.0 + 1, "path,nickname".to_owned(), 1, 1);
        assert_eq!(state_of(&open_writer(&file, &newer).unwrap()), new);
        let copy = copy_file(&file, old.0);
        assert_eq!(state_of(&Connection::open(&copy).unwrap()), old);

        // The older program says how to go back, and does it.
        let error = format!("{:#}", open(folder.path()).unwrap_err());
        let command = format!("`grooverr restore {}`", copy.display());
        assert!(error.contains(&command), "{error}");
        // A hard stop can leave them.
        for beside in beside(&file) {
            fs::write(beside, "of the newer database").unwrap();
        }
        restore(folder.path(), &copy).unwrap();
        let running = open(folder.path()).unwrap();
        assert_eq!(state_of(&Connection::open(&file).unwrap()), old);
        assert!(copy.exists());
        let mode = fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);

        let error = restore(folder.path(), &copy).unwrap_err().to_string();
        assert!(error.contains("another Grooverr"), "{error}");
        drop(running);
    }

    #[test]
    fn a_failed_upgrade_changes_nothing() {
        let (_folder, file, newer) = before_an_upgrade(
            "ALTER TABLE user ADD COLUMN nickname TEXT;
            DELETE FROM user;",
        );
        let old = state_of(&Connection::open(&file).unwrap());
        let error = open_writer(&file, &newer).unwrap_err().to_string();
        assert!(error.contains("the upgrade failed"), "{error}");
        assert_eq!(state_of(&Connection::open(&file).unwrap()), old);
        let copy = copy_file(&file, old.0);
        assert_eq!(state_of(&Connection::open(copy).unwrap()), old);
        open_writer(&file, MIGRATIONS).unwrap();
    }

    /// The first migration with another text in it, as while the project is unstable.
    fn edited(edits: &[(&str, &str)]) -> Vec<M<'static>> {
        let mut sql = include_str!("../../db/migrations/01-initial/up.sql").to_owned();
        for (old, new) in edits {
            assert!(sql.contains(old), "{old}");
            sql = sql.replacen(old, new, 1);
        }
        vec![M::up(String::leak(sql)).foreign_key_check()]
    }

    #[test]
    fn a_changed_table_keeps_what_fits() {
        let (_folder, file, _) = before_an_upgrade("");
        let old = state_of(&Connection::open(&file).unwrap());
        // A new column, one that is gone, and a table that is gone.
        let newer = edited(&[
            ("  player TEXT,", "  nickname TEXT NOT NULL DEFAULT 'none',"),
            ("CREATE TABLE profile_edit (", "CREATE TABLE of_profile ("),
        ]);
        let conn = open_writer(&file, &newer).unwrap_or_else(|error| panic!("{error:#}"));
        let new = state_of(&conn);
        assert_eq!((new.0, new.2, new.3), (old.0, 1, 1));
        assert!(
            new.1.contains("nickname") && !new.1.contains("player"),
            "{}",
            new.1
        );
        let hash = "SELECT secret_hash FROM api_key";
        let hash = conn.query_row(hash, [], |row| row.get::<_, String>(0));
        assert_eq!(hash.unwrap(), "hash");
        let names = tables(&conn).unwrap();
        assert!(names.contains(&"song".to_owned()) && !names.contains(&"profile_edit".to_owned()));
        assert_eq!(
            state_of(&Connection::open(copy_file(&file, old.0)).unwrap()),
            old
        );
        drop(conn);

        // Nothing is left to do at the next start, so the copy stays as it is.
        fs::remove_file(copy_file(&file, old.0)).unwrap();
        assert_eq!(state_of(&open_writer(&file, &newer).unwrap()), new);
        assert!(!copy_file(&file, old.0).exists());
    }

    #[test]
    fn a_table_that_does_not_fit_stays_empty_as_a_whole() {
        let (_folder, file, _) = before_an_upgrade("");
        // The rows of the users have no value for it, and those of the keys point to a user.
        let newer = edited(&[("  player TEXT,", "  nickname TEXT NOT NULL,")]);
        let conn = open_writer(&file, &newer).unwrap_or_else(|error| panic!("{error:#}"));
        let (_, _, users, keys) = state_of(&conn);
        assert_eq!((users, keys), (0, 0));
        let old = state_of(&Connection::open(copy_file(&file, 1)).unwrap());
        assert_eq!((old.2, old.3), (1, 1));
    }

    #[test]
    fn what_is_not_a_copy_is_not_put_back() {
        let (folder, file, newer) = before_an_upgrade("CREATE TABLE more (id INTEGER) STRICT;");
        let old = state_of(&Connection::open(&file).unwrap());
        let path = |name| folder.path().join(name);
        fs::write(
            path("text"),
            "not a database, but long enough to look at".repeat(30),
        )
        .unwrap();
        fs::write(path("empty"), "").unwrap();
        drop(open_writer(&path("newer"), &newer).unwrap());
        for name in ["text", "empty", "newer", "nothing"] {
            restore(folder.path(), Path::new(name)).unwrap_err();
            assert_eq!(state_of(&Connection::open(&file).unwrap()), old, "{name}");
            assert!(!path("grooverr.db.new").exists(), "{name}");
        }
    }

    #[test]
    fn a_second_program_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let first = open(folder.path()).unwrap();
        let error = open(folder.path()).unwrap_err().to_string();
        assert!(error.contains("another Grooverr"), "{error}");
        drop(first);
        open(folder.path()).unwrap();
    }

    #[tokio::test]
    async fn after_a_stop_all_is_in_one_file() {
        let folder = tempfile::tempdir().unwrap();
        let db = open(folder.path()).unwrap();
        db.read(|conn| Ok(version_of(conn)?)).await.unwrap();
        drop(db);
        let file = folder.path().join("grooverr.db");
        assert_eq!(beside(&file).map(|beside| beside.exists()), [false; 2]);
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
            error.contains("a newer Grooverr") && error.contains("There is no copy"),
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
            INSERT INTO site (path, enabled, state) VALUES ('sites/a', 1, 'ACTIVE');",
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
                count("site")
            ),
            (0, 1, 1)
        );
        let kept = conn
            .query_row("SELECT path FROM site", [], |row| row.get::<_, String>(0))
            .unwrap();
        assert_eq!(kept, "sites/a");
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
