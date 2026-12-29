//! ZIP archives, checked by the rules of DeadSync before anything is written into a library.

use std::{
    collections::{BTreeSet, HashSet},
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use zip::{ZipArchive, result::ZipError};

/// The largest archive that a download accepts.
pub(crate) const MAX_ARCHIVE_BYTES: u64 = 64 * 1024 * 1024 * 1024;
const MAX_ENTRIES: usize = 200_000;
const MAX_PATH_BYTES: usize = 768;
const MAX_UNCOMPRESSED_BYTES: u64 = 128 * 1024 * 1024 * 1024;
const UNCOMPRESSED_HEADROOM_BYTES: u64 = 256 * 1024 * 1024;
const GIB: u64 = 1024 * 1024 * 1024;

/// Where an archive goes in a library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Shape {
    /// A pack folder with this name, beside the other packs.
    Pack(String),
    /// A single song in the folder `Singles` with this name.
    Song(String),
}

/// What [`inspect`] learned from an archive before extraction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Plan {
    /// Where the archive goes.
    pub shape: Shape,
    /// The size of the archive.
    pub bytes: u64,
    /// The total size of the files in it.
    pub uncompressed: u64,
    /// The song folders in it, relative to its top folder. Empty when the top folder itself is the song.
    pub songs: Vec<String>,
}

impl Plan {
    /// The top-level folder of the archive.
    pub(crate) fn top(&self) -> &str {
        match &self.shape {
            Shape::Pack(top) | Shape::Song(top) => top,
        }
    }
}

/// An archive that is not safe to open, or that has no songs.
#[derive(Debug)]
pub(crate) struct Refused {
    /// What is wrong, as a sentence for a person.
    pub message: String,
}

impl Refused {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

/// Why an archive could not be imported.
#[derive(Debug)]
pub(crate) enum Failure {
    /// The archive itself is bad.
    Refused(Refused),
    /// The disk or a folder is bad.
    Storage {
        /// The file or folder that could not be used.
        path: PathBuf,
        /// The error of the system.
        error: io::Error,
    },
}

impl From<Refused> for Failure {
    fn from(refused: Refused) -> Self {
        Self::Refused(refused)
    }
}

/// Checks an archive, and says where its contents go.
///
/// # Errors
///
/// `Refused` for a bad archive, and `Storage` if the archive cannot be read from the disk.
pub(crate) fn inspect(path: &Path, bytes: u64) -> Result<Plan, Failure> {
    if bytes > MAX_ARCHIVE_BYTES {
        return Err(Refused::new(format!(
            "The archive is larger than {} GiB.",
            MAX_ARCHIVE_BYTES / GIB
        ))
        .into());
    }
    let file = File::open(path).map_err(|error| Failure::Storage {
        path: path.to_path_buf(),
        error,
    })?;
    let mut archive = ZipArchive::new(file).map_err(|error| zip_failure(error, path))?;
    if archive.is_empty() {
        return Err(Refused::new("The archive is empty.").into());
    }
    if archive.len() > MAX_ENTRIES {
        return Err(
            Refused::new(format!("The archive has more than {MAX_ENTRIES} entries.")).into(),
        );
    }
    let uncompressed_limit = bytes
        .saturating_mul(12)
        .saturating_add(UNCOMPRESSED_HEADROOM_BYTES)
        .min(MAX_UNCOMPRESSED_BYTES);
    let mut state = Inspect {
        prefix: None,
        total_bytes: 0,
        uncompressed_limit,
        has_simfile: false,
        direct_simfile: false,
        song_folders: BTreeSet::new(),
        output_files: HashSet::new(),
    };
    for index in 0..archive.len() {
        state.entry(&mut archive, index, path)?;
    }
    state.plan(bytes)
}

struct Inspect {
    prefix: Option<String>,
    total_bytes: u64,
    uncompressed_limit: u64,
    has_simfile: bool,
    direct_simfile: bool,
    song_folders: BTreeSet<String>,
    output_files: HashSet<String>,
}

impl Inspect {
    fn entry(
        &mut self,
        archive: &mut ZipArchive<File>,
        index: usize,
        path: &Path,
    ) -> Result<(), Failure> {
        let entry = archive
            .by_index(index)
            .map_err(|error| zip_failure(error, path))?;
        let name = entry
            .name()
            .map_err(|error| zip_failure(error, path))?
            .into_owned();
        if name.len() > MAX_PATH_BYTES {
            return Err(Refused::new(format!(
                "An entry path is longer than {MAX_PATH_BYTES} bytes: `{name}`."
            ))
            .into());
        }
        if entry.enclosed_name().is_none() {
            return Err(Refused::new(format!("`{name}` leaves the top-level folder.")).into());
        }
        if entry.is_symlink() {
            return Err(Refused::new(format!("`{name}` is a symbolic link.")).into());
        }
        let is_dir = entry.is_dir() || name.ends_with('\\');
        if !safe_unix_entry_type(entry.unix_mode(), is_dir) {
            return Err(Refused::new(format!("`{name}` is not a regular file or folder.")).into());
        }
        let parts = portable_parts(&name)?;
        let entry_prefix = parts
            .iter()
            .next()
            .ok_or_else(|| Refused::new(format!("`{name}` has no path.")))?;
        match &self.prefix {
            Some(expected) if expected != entry_prefix => {
                return Err(Refused::new("The archive has more than one top-level folder.").into());
            }
            None => self.prefix = Some(entry_prefix.to_owned()),
            _ => {}
        }
        if is_dir {
            return Ok(());
        }
        if parts.len == 1 {
            return Err(Refused::new(format!(
                "`{name}` is outside the top-level folder of the archive."
            ))
            .into());
        }
        self.total_bytes = self
            .total_bytes
            .checked_add(entry.size())
            .ok_or_else(|| Refused::new("The total size of the archive is too large."))?;
        if self.total_bytes > self.uncompressed_limit {
            return Err(Refused::new(format!(
                "The files in the archive are larger than {} bytes.",
                self.uncompressed_limit
            ))
            .into());
        }
        if !self.output_files.insert(parts.output_key()) {
            return Err(Refused::new(format!(
                "`{name}` has the same path as another entry, also ignoring capitals."
            ))
            .into());
        }
        if is_simfile(parts.last().unwrap_or_default()) {
            self.has_simfile = true;
            if parts.len == 2 {
                self.direct_simfile = true;
            } else if let Some(folder) = parts.iter().nth(1) {
                self.song_folders.insert(folder.to_owned());
            }
        }
        Ok(())
    }

    fn plan(self, bytes: u64) -> Result<Plan, Failure> {
        if !self.has_simfile {
            return Err(Refused::new("The archive has no .sm, .ssc or .dwi simfile.").into());
        }
        let top = self
            .prefix
            .ok_or_else(|| Refused::new("The archive has no entries."))?;
        if self.direct_simfile && !self.song_folders.is_empty() {
            return Err(Refused::new(
                "The archive has a simfile in its top folder and in folders below it.",
            )
            .into());
        }
        let shape = if self.direct_simfile {
            Shape::Song(top.clone())
        } else {
            Shape::Pack(top.clone())
        };
        let songs = if self.direct_simfile {
            Vec::new()
        } else {
            self.song_folders.into_iter().collect()
        };
        Ok(Plan {
            shape,
            bytes,
            uncompressed: self.total_bytes,
            songs,
        })
    }
}

/// Writes the contents of an archive below its top folder into `out`.
///
/// `check_stop` is asked after each entry. `Ok(false)` means it asked to stop before the end.
///
/// # Errors
///
/// `Refused` for a bad archive, and `Storage` if the files cannot be written.
pub(crate) fn extract(
    path: &Path,
    plan: &Plan,
    out: &Path,
    check_stop: &mut dyn FnMut() -> bool,
) -> Result<bool, Failure> {
    let file = File::open(path).map_err(|error| Failure::Storage {
        path: path.to_path_buf(),
        error,
    })?;
    let mut archive = ZipArchive::new(file).map_err(|error| zip_failure(error, path))?;
    fs::create_dir(out).map_err(|error| Failure::Storage {
        path: out.to_path_buf(),
        error,
    })?;
    let top = plan.top();
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| zip_failure(error, path))?;
        let name = entry
            .name()
            .map_err(|error| zip_failure(error, path))?
            .into_owned();
        let parts = portable_parts(&name)?;
        if parts.iter().next() != Some(top) {
            return Err(Refused::new("The top-level folder of the archive changed.").into());
        }
        if parts.len == 1 {
            continue;
        }
        let output = parts.output_path(out);
        let is_dir = entry.is_dir() || name.ends_with('\\');
        if is_dir {
            fs::create_dir_all(&output).map_err(|error| Failure::Storage {
                path: output,
                error,
            })?;
        } else {
            if let Some(parent) = output.parent() {
                fs::create_dir_all(parent).map_err(|error| Failure::Storage {
                    path: parent.to_path_buf(),
                    error,
                })?;
            }
            let expected = entry.size();
            let mut output_file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&output)
                .map_err(|error| Failure::Storage {
                    path: output.clone(),
                    error,
                })?;
            let mut limited = (&mut entry).take(expected.saturating_add(1));
            let mut buffer = vec![0_u8; 64 * 1024];
            let mut copied = 0_u64;
            loop {
                let read = limited
                    .read(&mut buffer)
                    .map_err(|error| Refused::new(format!("`{name}` cannot be read: {error}.")))?;
                if read == 0 {
                    break;
                }
                output_file
                    .write_all(&buffer[..read])
                    .map_err(|error| Failure::Storage {
                        path: output.clone(),
                        error,
                    })?;
                copied += read as u64;
            }
            if copied != expected {
                return Err(Refused::new(format!(
                    "`{name}` gave {copied} bytes, but the archive says {expected}."
                ))
                .into());
            }
        }
        if check_stop() {
            return Ok(false);
        }
    }
    Ok(true)
}

fn zip_failure(error: ZipError, path: &Path) -> Failure {
    match error {
        ZipError::Io(error) => Failure::Storage {
            path: path.to_path_buf(),
            error,
        },
        error => Failure::Refused(Refused::new(format!(
            "The file is not a ZIP archive that grooverr can open: {error}."
        ))),
    }
}

/// Only regular files and folders, like DeadSync.
fn safe_unix_entry_type(mode: Option<u32>, is_dir: bool) -> bool {
    const FILE_TYPE_MASK: u32 = 0o170_000;
    const REGULAR_FILE: u32 = 0o100_000;
    const DIRECTORY: u32 = 0o040_000;
    let Some(kind) = mode.map(|mode| mode & FILE_TYPE_MASK) else {
        return true;
    };
    kind == 0 || is_dir && kind == DIRECTORY || !is_dir && kind == REGULAR_FILE
}

fn is_simfile(name: &str) -> bool {
    Path::new(name)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            extension.eq_ignore_ascii_case("sm")
                || extension.eq_ignore_ascii_case("ssc")
                || extension.eq_ignore_ascii_case("dwi")
        })
}

/// The path of an entry, split as DeadSync does for archives from other systems.
struct Parts<'a> {
    name: &'a str,
    len: usize,
}

impl Parts<'_> {
    fn iter(&self) -> impl DoubleEndedIterator<Item = &str> + Clone {
        self.name.split(['/', '\\']).filter(|part| !part.is_empty())
    }

    fn last(&self) -> Option<&str> {
        self.iter().next_back()
    }

    fn output_key(&self) -> String {
        let mut key = String::with_capacity(self.name.len());
        for part in self.iter().skip(1) {
            if !key.is_empty() {
                key.push('/');
            }
            key.push_str(part);
        }
        if key.is_ascii() {
            key.make_ascii_lowercase();
            key
        } else {
            key.to_lowercase()
        }
    }

    fn output_path(&self, root: &Path) -> PathBuf {
        let mut path = PathBuf::with_capacity(root.as_os_str().len() + 1 + self.name.len());
        path.push(root);
        for part in self.iter().skip(1) {
            path.push(part);
        }
        path
    }
}

fn portable_parts(name: &str) -> Result<Parts<'_>, Failure> {
    if name.is_empty() || name.starts_with('/') || name.starts_with('\\') || name.contains('\0') {
        return Err(Refused::new(format!("`{name}` is not a safe path.")).into());
    }
    let mut len = 0_usize;
    for part in name.split(['/', '\\']) {
        if part.is_empty() {
            continue;
        }
        let is_prefix = len == 0;
        let drive_prefix = is_prefix
            && part.len() == 2
            && part.as_bytes()[0].is_ascii_alphabetic()
            && part.as_bytes()[1] == b':';
        let invalid_output_name = !is_prefix && part.chars().any(invalid_path_char);
        if part == "."
            || part == ".."
            || part.chars().any(char::is_control)
            || drive_prefix
            || invalid_output_name
        {
            return Err(Refused::new(format!("`{name}` has an unsafe path part.")).into());
        }
        len += 1;
    }
    if len == 0 {
        return Err(Refused::new(format!("`{name}` has no path.")).into());
    }
    Ok(Parts { name, len })
}

fn invalid_path_char(character: char) -> bool {
    character.is_control() || matches!(character, '<' | '>' | ':' | '"' | '|' | '?' | '*')
}

/// The folder name of one song, as DeadSync writes it.
///
/// DeadSync skips folders that start with `._`, so such a name gets one more `_`.
pub(crate) fn song_folder_name(raw: &str) -> String {
    const MAX_CHARS: usize = 160;
    const RESERVED: [&str; 22] = [
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
        "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    let trimmed = raw.trim();
    let mut name = String::with_capacity(trimmed.len().min(MAX_CHARS));
    let mut chars = 0_usize;
    for character in trimmed.chars() {
        if chars == MAX_CHARS {
            break;
        }
        if invalid_path_char(character) {
            if !name.ends_with('_') {
                name.push('_');
                chars += 1;
            }
        } else {
            name.push(character);
            chars += 1;
        }
    }
    name.truncate(name.trim_end_matches([' ', '.']).len());
    if name.is_empty() {
        return "Content Browser Song".to_owned();
    }
    let stem = name.split('.').next().unwrap_or_default();
    if name.starts_with("._")
        || RESERVED
            .iter()
            .any(|reserved| reserved.eq_ignore_ascii_case(stem))
    {
        name.insert(0, '_');
    }
    name
}
