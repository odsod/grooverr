//! ZIP archives, checked by the rules of DeadSync before anything is written into a folder.

use std::{
    collections::HashSet,
    fs::{File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use tokio_util::sync::CancellationToken;
use zip::{ZipArchive, result::ZipError};

use grooverr_proto::v1::{Problem, problem::Reason};

use crate::server::{files::FilesLock, problems};

/// The largest archive that a download accepts.
pub(crate) const MAX_ARCHIVE_BYTES: u64 = 64 * 1024 * 1024 * 1024;
const MAX_ENTRIES: usize = 200_000;
const MAX_PATH_BYTES: usize = 768;
const MAX_UNCOMPRESSED_BYTES: u64 = 128 * 1024 * 1024 * 1024;
const UNCOMPRESSED_HEADROOM_BYTES: u64 = 256 * 1024 * 1024;
const GIB: u64 = 1024 * 1024 * 1024;

/// What [`inspect`] learned from an archive before extraction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Plan {
    /// The folder of the pack in the library: the name of the release, or else the folder in the archive.
    pub(crate) pack_folder: String,
    /// The song folders in the archive, relative to the tree root.
    pub(crate) songs: Vec<String>,
    /// The folders above the songs: `Songs`, the folder of the pack, both or none.
    above: Vec<String>,
    has_pack_folder: bool,
}

impl Plan {
    pub(crate) fn has_pack_folder(&self) -> bool {
        self.has_pack_folder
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
    Refused(Refused),
    Storage {
        /// The file or folder that could not be used.
        path: PathBuf,
        /// The error of the system.
        error: io::Error,
    },
}

impl Failure {
    pub(crate) fn problem(self) -> Problem {
        match self {
            Self::Refused(refused) => problems::new(Reason::ARCHIVE_REFUSED, refused.message),
            Self::Storage { path, error } => {
                let what = format!("cannot be used: {error}");
                problems::storage_failed(&path.display().to_string(), &what)
            }
        }
    }
}

fn refused(message: impl Into<String>) -> Failure {
    Failure::Refused(Refused::new(message))
}

fn storage(path: &Path, error: io::Error) -> Failure {
    Failure::Storage {
        path: path.to_path_buf(),
        error,
    }
}

struct Entry {
    name: String,
    is_dir: bool,
}

/// Checks an archive, and says where its contents go.
///
/// `pack_name` is the name of the pack release, also for a song of it. A link or upload has none.
pub(crate) fn inspect(path: &Path, pack_name: Option<&str>) -> Result<Plan, Failure> {
    let file = File::open(path).map_err(|error| storage(path, error))?;
    let bytes = file.metadata().map_err(|error| storage(path, error))?.len();
    if bytes > MAX_ARCHIVE_BYTES {
        return Err(refused(format!(
            "The archive is larger than {} GiB.",
            MAX_ARCHIVE_BYTES / GIB
        )));
    }
    let mut archive = ZipArchive::new(file).map_err(|error| zip_failure(error, path))?;
    if archive.is_empty() {
        return Err(refused("The archive is empty."));
    }
    if archive.len() > MAX_ENTRIES {
        return Err(refused(format!(
            "The archive has more than {MAX_ENTRIES} entries."
        )));
    }
    let limit = bytes
        .saturating_mul(12)
        .saturating_add(UNCOMPRESSED_HEADROOM_BYTES)
        .min(MAX_UNCOMPRESSED_BYTES);
    let entries = read_entries(&mut archive, limit, path)?;
    plan_from(&entries, pack_name)
}

fn read_entries(
    archive: &mut ZipArchive<File>,
    limit: u64,
    path: &Path,
) -> Result<Vec<Entry>, Failure> {
    let mut entries = Vec::with_capacity(archive.len());
    let mut total = 0_u64;
    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|error| zip_failure(error, path))?;
        let name = entry
            .name()
            .map_err(|error| zip_failure(error, path))?
            .into_owned();
        if hidden(&name) {
            continue;
        }
        if name.len() > MAX_PATH_BYTES {
            return Err(refused(format!(
                "An entry path is longer than {MAX_PATH_BYTES} bytes: `{name}`."
            )));
        }
        if entry.enclosed_name().is_none() {
            return Err(refused(format!("`{name}` leaves the top-level folder.")));
        }
        if entry.is_symlink() {
            return Err(refused(format!("`{name}` is a symbolic link.")));
        }
        let is_dir = entry.is_dir() || name.ends_with('\\');
        if !safe_unix_entry_type(entry.unix_mode(), is_dir) {
            return Err(refused(format!(
                "`{name}` is not a regular file or folder."
            )));
        }
        let _ = portable_parts(&name)?;
        if !is_dir {
            total = total
                .checked_add(entry.size())
                .ok_or_else(|| refused("The total size of the archive is too large."))?;
            if total > limit {
                return Err(refused(format!(
                    "The files in the archive are larger than {limit} bytes."
                )));
            }
        }
        entries.push(Entry { name, is_dir });
    }
    Ok(entries)
}

fn plan_from(entries: &[Entry], pack_name: Option<&str>) -> Result<Plan, Failure> {
    let mut above: Option<Vec<&str>> = None;
    let mut songs = Vec::new();
    let mut song_set = HashSet::new();
    let mut has_pack_folder = false;
    let mut can_play = false;
    for entry in entries.iter().filter(|entry| !entry.is_dir) {
        let parts = portable_parts(&entry.name)?;
        if !is_simfile(parts.iter().next_back().unwrap_or_default()) {
            continue;
        }
        can_play |= !has_extension(&entry.name, "dwi");
        let parts = parts.iter().collect::<Vec<_>>();
        let has_outer = parts.len() > 2 && parts[0].eq_ignore_ascii_case("Songs");
        has_pack_folder = match parts.len() - usize::from(has_outer) {
            2 => false,
            3 => true,
            _ => {
                return Err(refused(format!(
                    "The simfile `{}` is not in X/ or P/X/.",
                    entry.name
                )));
            }
        };
        let (folders, song) = (&parts[..parts.len() - 2], parts[parts.len() - 2]);
        match &above {
            Some(known) if known.len() != folders.len() => {
                return Err(refused("The archive has simfiles at different depths."));
            }
            Some(known) if known != folders => {
                return Err(refused("The archive has more than one top-level folder."));
            }
            _ => above = Some(folders.to_vec()),
        }
        if song_set.insert(song.to_owned()) {
            songs.push(song.to_owned());
        }
    }
    let Some(above) = above else {
        return Err(refused("The archive has no .sm, .ssc or .dwi simfile."));
    };
    if !has_pack_folder && pack_name.is_none() && songs.len() > 1 {
        return Err(refused("The archive has more than one top-level folder."));
    }
    if !can_play {
        return Err(refused(
            "The archive has only `.dwi` simfiles, which DeadSync cannot read.",
        ));
    }
    let pack_folder = match pack_name {
        Some(name) => folder_name(name),
        None if has_pack_folder => folder_name(above[above.len() - 1]),
        None => "Singles".to_owned(),
    };
    let above = above.into_iter().map(str::to_owned).collect::<Vec<_>>();
    let mut output_files = HashSet::new();
    for entry in entries {
        let parts = portable_parts(&entry.name)?;
        if !is_below(&parts, entry.is_dir, &above)? {
            continue;
        }
        if !has_pack_folder {
            let first = parts.iter().nth(above.len()).unwrap_or_default();
            let is_loose = parts.len == above.len() + 1 && !entry.is_dir;
            if is_loose && pack_name.is_none() {
                return Err(refused(outside(&entry.name)));
            }
            if !is_loose && !song_set.contains(first) {
                return Err(refused(format!(
                    "`{}` is not in a song folder.",
                    entry.name
                )));
            }
        }
        if !entry.is_dir && !output_files.insert(parts.output_key(above.len())) {
            return Err(refused(format!(
                "`{}` has the same path as another entry, also ignoring capitals.",
                entry.name
            )));
        }
    }
    Ok(Plan {
        pack_folder,
        songs,
        above,
        has_pack_folder,
    })
}

/// If an entry is below the folders above the songs, and so is unpacked. These folders themselves and loose files beside
/// them are not. Anything else beside them is refused.
fn is_below(parts: &Parts<'_>, is_dir: bool, above: &[String]) -> Result<bool, Failure> {
    let folders = parts.len - usize::from(!is_dir);
    if parts
        .iter()
        .zip(above)
        .take(folders)
        .any(|(part, folder)| part != folder)
    {
        return Err(refused(outside(parts.name)));
    }
    Ok(parts.len > above.len())
}

fn outside(name: &str) -> String {
    format!("`{name}` is outside the top-level folder.")
}

/// Writes the contents of an archive into `out`. After each entry it looks at `stop`, and `false` means that
/// it did not come to the end.
pub(crate) fn extract(
    files: &FilesLock,
    path: &Path,
    plan: &Plan,
    out: &Path,
    stop: &CancellationToken,
) -> Result<bool, Failure> {
    let file = File::open(path).map_err(|error| storage(path, error))?;
    let mut archive = ZipArchive::new(file).map_err(|error| zip_failure(error, path))?;
    files.create_dir(out).map_err(|error| storage(out, error))?;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| zip_failure(error, path))?;
        let name = entry
            .name()
            .map_err(|error| zip_failure(error, path))?
            .into_owned();
        if hidden(&name) {
            continue;
        }
        let parts = portable_parts(&name)?;
        let is_dir = entry.is_dir() || name.ends_with('\\');
        if !is_below(&parts, is_dir, &plan.above)? {
            continue;
        }
        let output = parts.output_path(out, plan.above.len());
        if is_dir {
            files
                .create_dir(&output)
                .map_err(|error| storage(&output, error))?;
        } else {
            if let Some(parent) = output.parent() {
                files
                    .create_dir(parent)
                    .map_err(|error| storage(parent, error))?;
            }
            let expected = entry.size();
            files
                .create(&output, &[])
                .map_err(|error| storage(&output, error))?;
            let mut output_file = OpenOptions::new()
                .write(true)
                .open(&output)
                .map_err(|error| storage(&output, error))?;
            let mut limited = (&mut entry).take(expected.saturating_add(1));
            let mut buffer = vec![0_u8; 64 * 1024];
            let mut copied = 0_u64;
            loop {
                let read = limited
                    .read(&mut buffer)
                    .map_err(|error| refused(format!("`{name}` cannot be read: {error}.")))?;
                if read == 0 {
                    break;
                }
                output_file
                    .write_all(&buffer[..read])
                    .map_err(|error| storage(&output, error))?;
                copied += read as u64;
            }
            if copied != expected {
                return Err(refused(format!(
                    "`{name}` gave {copied} bytes, but the archive says {expected}."
                )));
            }
        }
        if stop.is_cancelled() {
            return Ok(false);
        }
    }
    Ok(true)
}

fn hidden(name: &str) -> bool {
    name.split(['/', '\\']).any(|part| part.starts_with("._"))
}

fn zip_failure(error: ZipError, path: &Path) -> Failure {
    match error {
        ZipError::Io(error) => storage(path, error),
        error => Failure::Refused(Refused::new(format!(
            "The file is not a ZIP archive that Grooverr can open: {error}."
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
    ["sm", "ssc", "dwi"]
        .iter()
        .any(|extension| has_extension(name, extension))
}

fn has_extension(name: &str, extension: &str) -> bool {
    Path::new(name)
        .extension()
        .is_some_and(|found| found.eq_ignore_ascii_case(extension))
}

/// The path of an entry, split as DeadSync does for archives from other systems.
struct Parts<'a> {
    name: &'a str,
    len: usize,
}

impl<'a> Parts<'a> {
    fn iter(&self) -> impl DoubleEndedIterator<Item = &'a str> + Clone + use<'a> {
        self.name.split(['/', '\\']).filter(|part| !part.is_empty())
    }

    fn output_key(&self, skip: usize) -> String {
        let mut key = String::with_capacity(self.name.len());
        for part in self.iter().skip(skip) {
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

    fn output_path(&self, root: &Path, skip: usize) -> PathBuf {
        let mut path = PathBuf::with_capacity(root.as_os_str().len() + 1 + self.name.len());
        path.push(root);
        for part in self.iter().skip(skip) {
            path.push(part);
        }
        path
    }
}

fn portable_parts(name: &str) -> Result<Parts<'_>, Failure> {
    if name.is_empty() || name.starts_with('/') || name.starts_with('\\') || name.contains('\0') {
        return Err(refused(format!("`{name}` is not a safe path.")));
    }
    let mut len = 0_usize;
    for part in name.split(['/', '\\']) {
        if part.is_empty() {
            continue;
        }
        let drive = len == 0
            && part.len() == 2
            && part.as_bytes()[0].is_ascii_alphabetic()
            && part.as_bytes()[1] == b':';
        if part == "." || part == ".." || drive || part.chars().any(invalid_path_char) {
            return Err(refused(format!("`{name}` has an unsafe path part.")));
        }
        len += 1;
    }
    if len == 0 {
        return Err(refused(format!("`{name}` has no path.")));
    }
    Ok(Parts { name, len })
}

fn invalid_path_char(character: char) -> bool {
    character.is_control() || matches!(character, '<' | '>' | ':' | '"' | '|' | '?' | '*')
}

/// The folder name that DeadSync reads and every system accepts.
///
/// DeadSync skips folders that start with `._`, so such a name gets one more `_`. The same rule is
/// for the folder of a pack and of a single song.
pub(crate) fn folder_name(raw: &str) -> String {
    const MAX_CHARS: usize = 160;
    const RESERVED: &[&str] = &[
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
