//! All changes to files of the user (ADR-0016). A file is written beside the old one and then takes its place, so the game
//! never reads a half one.

use std::{
    fs::{self, File},
    io::{self, Write},
    path::{Component, Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};

use rusqlite::Connection;
use rustix::{
    fs::{CWD, RenameFlags, renameat_with},
    io::Errno,
};
use tokio::sync::{Mutex, OwnedMutexGuard};

use crate::server::{
    config::Config,
    database::Db,
    error::{self, Error},
    problems,
    work::blocking,
};

/// Our half files end with this. The next start deletes those that a crash left.
const HALF_FILE: &str = ".grooverr-part";

/// Changes files. Whoever changes a playlist, a profile or a projection holds the lock from the first read to the last write.
#[derive(Debug, Clone, Default)]
pub struct Files {
    lock: Arc<Mutex<()>>,
    /// How many changes can still be made, plus one. 0 is no limit.
    changes_left: Arc<AtomicUsize>,
}

/// The right to change files, until it and its clones are dropped.
#[derive(Debug, Clone)]
pub struct FilesLock {
    _guard: Arc<OwnedMutexGuard<()>>,
    changes_left: Arc<AtomicUsize>,
}

impl Files {
    /// Waits until nobody else changes files. One lock is enough: a change takes milliseconds.
    pub async fn lock(&self) -> FilesLock {
        FilesLock {
            _guard: Arc::new(Arc::clone(&self.lock).lock_owned().await),
            changes_left: Arc::clone(&self.changes_left),
        }
    }

    /// For tests: after this number of changes, each one fails. So the files are as if the server was killed there.
    pub fn stop_after(&self, changes: usize) {
        self.changes_left.store(changes + 1, Ordering::Relaxed);
    }
}

impl FilesLock {
    fn count(&self) -> io::Result<()> {
        match self.changes_left.load(Ordering::Relaxed) {
            0 => {}
            1 => return Err(io::Error::other("a test stopped the server here")),
            left => self.changes_left.store(left - 1, Ordering::Relaxed),
        }
        Ok(())
    }

    /// Writes a file, new or in place of the old one. It gets its rights from the umask, also in place of a private file.
    ///
    /// # Errors
    ///
    /// If the folder cannot be written. Then the old file is as before.
    pub fn replace(&self, file: &Path, content: &[u8]) -> io::Result<()> {
        self.count()?;
        let mut half = file.as_os_str().to_owned();
        half.push(HALF_FILE);
        let half = Path::new(&half);
        let written = write_through(half, content).and_then(|()| fs::rename(half, file));
        if written.is_err() {
            // It is of no use, and the error of the write says more than one of this.
            let _: io::Result<()> = fs::remove_file(half);
        }
        written
    }

    /// Writes a new file into a folder that nobody reads yet. It does not wait for the disk.
    ///
    /// # Errors
    ///
    /// If the folder cannot be written.
    pub fn create(&self, file: &Path, content: &[u8]) -> io::Result<()> {
        self.count()?;
        fs::write(file, content)
    }

    /// Makes a folder, and those above it.
    ///
    /// # Errors
    ///
    /// If a folder above it cannot be written.
    pub fn create_dir(&self, folder: &Path) -> io::Result<()> {
        self.count()?;
        fs::create_dir_all(folder)
    }

    /// Gives a file or folder another name on the same disk.
    ///
    /// # Errors
    ///
    /// If there is something with the new name already.
    pub fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.count()?;
        // The system would replace a file without a word.
        match renameat_with(CWD, from, CWD, to, RenameFlags::NOREPLACE) {
            // Some disks cannot do that in one step, such as NFS. We have the lock, so a look before is almost as good.
            Err(Errno::INVAL) if fs::symlink_metadata(to).is_err() => fs::rename(from, to),
            Err(Errno::INVAL) => Err(io::ErrorKind::AlreadyExists.into()),
            renamed => Ok(renamed?),
        }
    }

    /// Moves a file or folder that is complete to its place, on the same disk. What is there goes to `aside` first, because the
    /// system cannot replace a folder. Then `aside` is to be deleted.
    ///
    /// # Errors
    ///
    /// If one of the folders cannot be written.
    pub fn move_into_place(&self, from: &Path, to: &Path, aside: &Path) -> io::Result<()> {
        if fs::symlink_metadata(to).is_ok() {
            self.count()?;
            fs::rename(to, aside)?;
        }
        self.count()?;
        fs::rename(from, to)
    }

    /// Makes a hard link, or a copy with the same time if the disk cannot link the two places. If `from` is a link of the
    /// person, the file that it points to counts.
    ///
    /// # Errors
    ///
    /// If neither works.
    pub fn link_or_copy(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.count()?;
        let from = fs::canonicalize(from)?;
        match fs::hard_link(&from, to) {
            Err(error)
                if [
                    io::ErrorKind::CrossesDevices,
                    io::ErrorKind::Unsupported,
                    io::ErrorKind::PermissionDenied,
                    io::ErrorKind::TooManyLinks,
                ]
                .contains(&error.kind()) =>
            {
                let mut original = File::open(from)?;
                let mut copy = File::create_new(to)?;
                io::copy(&mut original, &mut copy)?;
                copy.set_modified(original.metadata()?.modified()?)
            }
            linked => linked,
        }
    }

    /// If a hard link to `file` can be made in `folder`. It makes one and deletes it.
    #[must_use]
    pub fn can_link(&self, file: &Path, folder: &Path) -> bool {
        let link = folder.join(format!("link{HALF_FILE}"));
        let linked = fs::hard_link(file, &link).is_ok();
        // One that is left from a crash is deleted here too.
        let deleted = fs::remove_file(&link).is_ok();
        linked && deleted
    }

    /// Deletes a folder with all that is in it. It does not follow links.
    ///
    /// # Errors
    ///
    /// If something in it cannot be deleted. The rest can be gone then.
    pub fn remove_tree(&self, folder: &Path) -> io::Result<()> {
        self.count()?;
        fs::remove_dir_all(folder)
    }

    /// Deletes a file.
    ///
    /// # Errors
    ///
    /// If it is not there, or the folder cannot be written.
    pub fn delete(&self, file: &Path) -> io::Result<()> {
        self.count()?;
        fs::remove_file(file)
    }
}

/// Waits for the disk. Else a power cut after the rename can leave an empty file.
fn write_through(file: &Path, content: &[u8]) -> io::Result<()> {
    let mut file = File::create(file)?;
    file.write_all(content)?;
    file.sync_all()
}

/// The path of `file` in the folder `root`, to save in the index. Nothing if it is outside of it, or is not UTF-8.
///
/// It looks only at the text, because the danger is a `..` or a full path in a simfile from the web. A link in the folder is
/// there because the person wants it, so it is not followed.
#[must_use]
pub fn relative_in(root: &Path, file: &Path) -> Option<String> {
    let file = without_dots(file)?;
    let relative = file.strip_prefix(without_dots(root)?).ok()?;
    Some(relative.to_str()?.to_owned())
}

/// The same path without `.` and `..`. Nothing if it goes above the first folder.
fn without_dots(path: &Path) -> Option<PathBuf> {
    let mut plain = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                if !plain.pop() {
                    return None;
                }
            }
            part => plain.push(part),
        }
    }
    Some(plain)
}

/// Deletes the half files that a crash left in `folder` and below it.
///
/// # Errors
///
/// If the folder cannot be read.
pub fn delete_half_files(folder: &Path) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            delete_half_files(&entry.path())?;
        } else if entry.file_name().to_string_lossy().ends_with(HALF_FILE) {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(())
}

/// What an explicit delete removes from the libraries and the projections.
#[derive(Debug)]
pub enum Original {
    /// One song folder in its pack.
    Song {
        /// The folder name of the pack.
        pack_folder: String,
        /// The folder name of the song.
        song_folder: String,
    },
    /// The whole pack folder.
    Pack {
        /// The folder name of the pack.
        pack_folder: String,
    },
}

/// Removes a song or pack from all projections and then from every library that has it (ADR-0004).
///
/// The caller holds the lock on files and keeps it until the index has changed too. Nothing is removed
/// if a library that has the folder is not writable or is `FAILED`.
///
/// # Errors
///
/// `BLOCKED_BY_PROBLEM` with `STORAGE_FAILED` if a folder cannot be used.
pub async fn remove_original(
    db: &Db,
    config: &Config,
    files: &FilesLock,
    original: Original,
) -> Result<(), Error> {
    let projections_dir = config.projections_dir.clone();
    let (libraries, projections) = db
        .read(move |conn| {
            let libraries = libraries(conn)?;
            let mut projections = conn.prepare("SELECT path FROM projection")?;
            let projections = projections.query_map([], |row| row.get::<_, String>(0))?;
            let projections = projections
                .collect::<Result<Vec<_>, _>>()?
                .into_iter()
                .filter_map(|path| {
                    path.strip_prefix("projections/")
                        .map(|name| projections_dir.join(name))
                })
                .collect::<Vec<_>>();
            Ok((libraries, projections))
        })
        .await?;
    let files = files.clone();
    blocking(move || remove_original_now(&libraries, &projections, &original, &files)).await
}

#[derive(Debug)]
struct LibraryFolder {
    folder: String,
    state: String,
    writable: bool,
}

fn libraries(conn: &Connection) -> Result<Vec<LibraryFolder>, Error> {
    let sql = "SELECT library.folder, ifnull(library_state.state, ''), ifnull(library_state.writable, 0)
        FROM library LEFT JOIN library_state ON library_state.library = library.path ORDER BY library.path";
    let mut libraries = conn.prepare(sql)?;
    let libraries = libraries.query_map([], |row| {
        Ok(LibraryFolder {
            folder: row.get(0)?,
            state: row.get(1)?,
            writable: row.get(2)?,
        })
    })?;
    Ok(libraries.collect::<Result<Vec<_>, _>>()?)
}

fn remove_original_now(
    libraries: &[LibraryFolder],
    projections: &[PathBuf],
    original: &Original,
    files: &FilesLock,
) -> Result<(), Error> {
    let (pack_folder, song_folder) = match original {
        Original::Song {
            pack_folder,
            song_folder,
        } => (pack_folder.as_str(), Some(song_folder.as_str())),
        Original::Pack { pack_folder } => (pack_folder.as_str(), None),
    };
    // Check every folder before the first one goes.
    let mut originals = Vec::new();
    for library in libraries {
        if library.state == "FAILED" {
            return Err(blocked_folder(
                Path::new(&library.folder),
                "is not available",
            ));
        }
        let root = Path::new(&library.folder);
        let Some(pack) =
            find_pack(root, pack_folder).map_err(|cause| error::storage_failed(root, &cause))?
        else {
            continue;
        };
        let folder = match song_folder {
            Some(song_folder) => {
                let Some(song) = find_child(&pack, song_folder)
                    .map_err(|cause| error::storage_failed(&pack, &cause))?
                else {
                    continue;
                };
                song
            }
            None => pack,
        };
        if !library.writable {
            return Err(blocked_folder(root, "is not writable"));
        }
        originals.push(folder);
    }
    for projection in projections {
        let folder = match song_folder {
            Some(song_folder) => projection.join(pack_folder).join(song_folder),
            None => projection.join(pack_folder),
        };
        remove_if_there(files, &folder)?;
    }
    for folder in originals {
        remove_if_there(files, &folder)?;
    }
    Ok(())
}

fn remove_if_there(files: &FilesLock, folder: &Path) -> Result<(), Error> {
    match files.remove_tree(folder) {
        Ok(()) => Ok(()),
        Err(cause) if cause.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(cause) => Err(error::storage_failed(folder, &cause)),
    }
}

fn blocked_folder(folder: &Path, what: &str) -> Error {
    let folder = folder.display().to_string();
    error::blocked_by_problem(problems::storage_failed(&folder, what))
}

/// A pack can be flat, or one folder down in a series folder.
fn find_pack(root: &Path, name: &str) -> io::Result<Option<PathBuf>> {
    if let Some(found) = find_child(root, name)? {
        return Ok(Some(found));
    }
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if !entry.path().is_dir() {
            continue;
        }
        match find_child(&entry.path(), name) {
            Ok(Some(found)) => return Ok(Some(found)),
            Ok(None) => {}
            Err(cause) if cause.kind() == io::ErrorKind::NotFound => {}
            Err(cause) => return Err(cause),
        }
    }
    Ok(None)
}

fn find_child(parent: &Path, name: &str) -> io::Result<Option<PathBuf>> {
    for entry in fs::read_dir(parent)? {
        let entry = entry?;
        if !entry.path().is_dir() {
            continue;
        }
        if entry
            .file_name()
            .to_str()
            .is_some_and(|found| found.eq_ignore_ascii_case(name))
        {
            return Ok(Some(entry.path()));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_stays_in_its_folder() {
        for (file, expected) in [
            ("/packs/A/Song/banner.png", Some("A/Song/banner.png")),
            ("/packs/A/Song/../banner.png", Some("A/banner.png")),
            ("/packs/./A/banner.png", Some("A/banner.png")),
            ("/packs/A/Song/../../../etc/passwd", None),
            ("/packs/../../../etc/passwd", None),
            ("/etc/passwd", None),
            // Only the start of the name is the same.
            ("/packs-2/A/banner.png", None),
        ] {
            let found = relative_in(Path::new("/packs"), Path::new(file));
            assert_eq!(found.as_deref(), expected, "{file}");
        }
    }

    #[tokio::test]
    async fn a_write_that_fails_leaves_the_old_file() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("list.txt");
        let files = Files::default().lock().await;
        files.replace(&file, b"old").unwrap();
        fs::create_dir(folder.path().join("list.txt.grooverr-part")).unwrap();
        files.replace(&file, b"new").unwrap_err();
        assert_eq!(fs::read(&file).unwrap(), b"old");
    }

    #[tokio::test]
    async fn a_new_name_never_replaces_a_file() {
        let folder = tempfile::tempdir().unwrap();
        let (old, new) = (folder.path().join("old"), folder.path().join("new"));
        fs::write(&old, "old").unwrap();
        let files = Files::default().lock().await;
        files.link_or_copy(&old, &new).unwrap();
        files.rename(&old, &new).unwrap_err();
        files.rename(&old, &folder.path().join("other")).unwrap();
        assert!(!old.exists() && new.exists());
    }

    #[test]
    fn half_files_are_deleted() {
        let folder = tempfile::tempdir().unwrap();
        fs::create_dir(folder.path().join("profile")).unwrap();
        let half = folder.path().join("profile/a.ini.grooverr-part");
        let whole = folder.path().join("profile/a.ini");
        fs::write(&half, "").unwrap();
        fs::write(&whole, "").unwrap();
        delete_half_files(folder.path()).unwrap();
        assert!(!half.exists() && whole.exists());
    }
}
