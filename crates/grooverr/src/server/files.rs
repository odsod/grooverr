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

use grooverr_core::id::sha256;
use rustix::{
    fs::{CWD, RenameFlags, renameat_with},
    io::Errno,
};
use tokio::sync::{Mutex, OwnedMutexGuard};

use crate::server::error::{self, Error};

/// Our half files end with this. The next start deletes those that a crash left.
const HALF_FILE: &str = ".grooverr-part";

/// Changes files. Whoever changes files holds the lock from the first read to the last write.
#[derive(Debug, Clone, Default)]
pub struct Files {
    lock: Arc<Mutex<()>>,
    /// How many changes can still be made, plus one. 0 is no limit.
    changes_left: Arc<AtomicUsize>,
}

/// The name of a file from a field of a request, without the spaces around it.
///
/// # Errors
///
/// `INVALID_FIELD` if it is empty, too long, or has a path part.
pub fn file_name(field: &str, name: Option<&str>) -> Result<String, Error> {
    // The most bytes that a file name can have on Linux, without what we put after it.
    const MAX_BYTES: usize = 237;
    let name = name.unwrap_or_default().trim();
    let is_wrong = |letter: char| letter.is_control() || ['/', '\\'].contains(&letter);
    if name.is_empty() || name.len() > MAX_BYTES || name.contains(is_wrong) {
        let why = format!(
            "It must have 1 to {MAX_BYTES} bytes without the spaces around it, and no `/`, `\\` or control characters, because it is the name of a file."
        );
        return Err(error::invalid_field(field, &why));
    }
    Ok(name.to_owned())
}

/// The right to change files, until it and its clones are dropped.
#[derive(Debug, Clone)]
pub struct FilesLock {
    _guard: Option<Arc<OwnedMutexGuard<()>>>,
    changes_left: Arc<AtomicUsize>,
}

impl Files {
    /// Waits until nobody else changes files. One lock is enough: a change takes milliseconds.
    pub async fn lock(&self) -> FilesLock {
        FilesLock {
            _guard: Some(Arc::new(Arc::clone(&self.lock).lock_owned().await)),
            changes_left: Arc::clone(&self.changes_left),
        }
    }

    /// The right to change what nobody else reads, such as what a download unpacks in `._grooverr`. It takes minutes, so nobody
    /// waits for it.
    #[must_use]
    pub fn unshared(&self) -> FilesLock {
        FilesLock {
            _guard: None,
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

/// What is in a folder, sorted by name, so that the same thing comes first each time. Nothing if there is no such folder.
///
/// # Errors
///
/// If it is there and cannot be read.
pub fn list(folder: &Path) -> io::Result<Option<Vec<PathBuf>>> {
    let entries = match fs::read_dir(folder) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        entries => entries?,
    };
    let entries = entries.map(|entry| Ok(entry?.path()));
    let mut entries = entries.collect::<io::Result<Vec<_>>>()?;
    entries.sort();
    Ok(Some(entries))
}

/// What has this name in a folder. The game does not look at capitals, so another one can fit too. Nothing if there is none, or
/// no such folder.
///
/// # Errors
///
/// If the folder is there and cannot be read.
pub fn child(folder: &Path, name: &str) -> io::Result<Option<PathBuf>> {
    let entries = list(folder)?.unwrap_or_default().into_iter();
    let same = entries.filter(|path| {
        let own = path.file_name();
        own.is_some_and(|own| own.eq_ignore_ascii_case(name))
    });
    Ok(same.min_by_key(|path| path.file_name() != Some(name.as_ref())))
}

/// Says if a file is still the same one, for the `etag` of its resource.
#[must_use]
pub fn etag(content: &[u8]) -> String {
    sha256(content)[..16].to_owned()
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
    async fn a_complete_folder_takes_the_place_of_the_old_one() {
        let folder = tempfile::tempdir().unwrap();
        let from = folder.path().join("from");
        let to = folder.path().join("to");
        let aside = folder.path().join("aside");
        fs::create_dir(&from).unwrap();
        fs::write(from.join("new.txt"), "new").unwrap();
        fs::create_dir(&to).unwrap();
        fs::write(to.join("old.txt"), "old").unwrap();
        let files = Files::default().lock().await;
        files.move_into_place(&from, &to, &aside).unwrap();
        assert_eq!(fs::read_to_string(to.join("new.txt")).unwrap(), "new");
        assert_eq!(fs::read_to_string(aside.join("old.txt")).unwrap(), "old");
        assert!(!from.exists());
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
    fn a_child_with_the_same_capitals_comes_first() {
        let folder = tempfile::tempdir().unwrap();
        for name in ["PLAYLISTS", "Playlists", "playlists"] {
            fs::create_dir(folder.path().join(name)).unwrap();
        }
        let found = |name| child(folder.path(), name).unwrap();
        assert_eq!(found("Playlists"), Some(folder.path().join("Playlists")));
        assert_eq!(found("playLists"), Some(folder.path().join("PLAYLISTS")));
        assert_eq!(found("other"), None);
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
