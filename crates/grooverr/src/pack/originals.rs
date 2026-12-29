//! Where the originals of corrected files are kept, and how to correct and restore them (ADR-0004).
//!
//! Only this module knows where originals are: `<Pack>/._grooverr/<path of the file in the pack>`.

use std::{
    fs::{self, File, FileTimes},
    io,
    path::{Path, PathBuf},
    time::SystemTime,
};

use grooverr_deadsync::correct::{ITG_OFFSET_SECONDS, edit_pack_ini, is_simfile, move_offsets};
use grooverr_proto::v1::Pack;
use rusqlite::{Connection, OptionalExtension};

use crate::server::{
    error::{self, Error},
    files::{FilesLock, child, list},
    problems,
};

const HIDDEN: &str = "._grooverr";

fn hidden_dir(pack_dir: &Path) -> PathBuf {
    pack_dir.join(HIDDEN)
}

fn original_path(pack_dir: &Path, relative: &Path) -> PathBuf {
    hidden_dir(pack_dir).join(relative)
}

/// If the present file differs from its original, and the original is kept.
pub(crate) fn is_corrected(present: &Path, original: &Path) -> bool {
    match (fs::read(present), fs::read(original)) {
        (Ok(present), Ok(original)) => present != original,
        _ => false,
    }
}

/// If `Pack.ini` is corrected, and has an original.
pub(crate) fn pack_corrected(pack_dir: &Path) -> bool {
    let Ok(present) = child(pack_dir, "Pack.ini") else {
        return false;
    };
    let Ok(original) = child(&hidden_dir(pack_dir), "Pack.ini") else {
        return false;
    };
    present
        .as_deref()
        .zip(original.as_deref())
        .is_some_and(|(present, original)| is_corrected(present, original))
}

/// If an original is kept for a simfile, and if it differs from the present file.
pub(crate) fn song_state(pack_dir: &Path, relative_simfile: &Path, present: &Path) -> (bool, bool) {
    let original = original_path(pack_dir, relative_simfile);
    let kept = original.is_file();
    (kept, kept && is_corrected(present, &original))
}

fn storage(path: &Path, error: &io::Error) -> Error {
    error::storage_failed(path, error)
}

pub(crate) fn blocked_folder(folder: &Path, what: &str) -> Error {
    let folder = folder.display().to_string();
    error::blocked_by_problem(problems::storage_failed(&folder, what))
}

#[derive(Debug)]
pub(crate) struct Folder {
    pub directory: String,
    pub state: String,
    pub writable: bool,
}

fn ensure_writable(folders: &[Folder]) -> Result<(), Error> {
    for folder in folders {
        if folder.state == "FAILED" {
            return Err(blocked_folder(
                Path::new(&folder.directory),
                "is not available",
            ));
        }
        if !folder.writable {
            return Err(blocked_folder(
                Path::new(&folder.directory),
                "is not writable",
            ));
        }
    }
    Ok(())
}

#[derive(Debug)]
pub(crate) struct Song {
    pub dir: PathBuf,
    pub pack_dir: PathBuf,
    pub relative_dir: PathBuf,
}

#[derive(Debug)]
pub(crate) struct Layout {
    pub path: String,
    pub pack_dir: PathBuf,
    pub folders: Vec<Folder>,
    pub songs: Vec<Song>,
}

fn song_layout(row: &rusqlite::Row<'_>, offset: usize) -> rusqlite::Result<(Song, Folder)> {
    let directory: String = row.get(offset)?;
    let place: String = row.get(offset + 1)?;
    let place_path = Path::new(&place);
    let parent = place_path.parent().unwrap_or_else(|| Path::new(""));
    let pack_dir = PathBuf::from(&directory).join(parent);
    let relative_dir = place_path
        .strip_prefix(parent)
        .unwrap_or(place_path)
        .to_path_buf();
    let layout = Song {
        dir: PathBuf::from(&directory).join(place_path),
        pack_dir,
        relative_dir,
    };
    let folder = Folder {
        directory,
        state: row.get(offset + 2)?,
        writable: row.get(offset + 3)?,
    };
    Ok((layout, folder))
}

/// Reads what is needed to change all files of a pack.
pub(crate) fn load_pack(conn: &Connection, pack_path: &str) -> Result<Layout, Error> {
    let row = conn
        .query_row(
            "SELECT pack.id, folder.directory, pack.place, ifnull(folder_state.state, ''),
                    ifnull(folder_state.writable, 0)
                FROM pack JOIN folder ON folder.path = pack.folder
                    LEFT JOIN folder_state ON folder_state.folder = folder.path
                WHERE pack.path = ?",
            [pack_path],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| error::not_found(pack_path))?;
    let (id, directory, place, state, writable): (i64, String, String, String, bool) = row;
    let pack_dir = PathBuf::from(&directory).join(&place);
    let mut folders = vec![Folder {
        directory,
        state,
        writable,
    }];
    let mut songs = Vec::new();
    let mut statement = conn.prepare(
        "SELECT folder.directory, song.place, ifnull(folder_state.state, ''),
                ifnull(folder_state.writable, 0)
            FROM song JOIN folder ON folder.path = song.folder
                LEFT JOIN folder_state ON folder_state.folder = folder.path
            WHERE song.pack = ? ORDER BY song.path",
    )?;
    let rows = statement.query_map([id], |row| song_layout(row, 0))?;
    for row in rows {
        let (song, folder) = row?;
        if !folders
            .iter()
            .any(|known| known.directory == folder.directory)
        {
            folders.push(folder);
        }
        songs.push(song);
    }
    Ok(Layout {
        path: pack_path.to_owned(),
        pack_dir,
        folders,
        songs,
    })
}

/// Reads what is needed to change the files of one song.
pub(crate) fn load_song(conn: &Connection, song_path: &str) -> Result<Layout, Error> {
    let row = conn
        .query_row(
            "SELECT pack.path, folder.directory, song.place, ifnull(folder_state.state, ''),
                    ifnull(folder_state.writable, 0)
                FROM song JOIN pack ON pack.id = song.pack JOIN folder ON folder.path = song.folder
                    LEFT JOIN folder_state ON folder_state.folder = folder.path
                WHERE song.path = ?",
            [song_path],
            |row| {
                let (song, folder) = song_layout(row, 1)?;
                Ok((row.get(0)?, song, folder))
            },
        )
        .optional()?
        .ok_or_else(|| error::not_found(song_path))?;
    let (path, song, folder): (String, Song, Folder) = row;
    Ok(Layout {
        path,
        pack_dir: song.pack_dir.clone(),
        folders: vec![folder],
        songs: vec![song],
    })
}

enum Op {
    CreateDir(PathBuf),
    Write {
        path: PathBuf,
        bytes: Vec<u8>,
    },
    Delete(PathBuf),
    RemoveTree(PathBuf),
    RemoveSongOriginals {
        pack_dir: PathBuf,
        relative_dir: PathBuf,
    },
}

struct DirTime {
    path: PathBuf,
    accessed: SystemTime,
    modified: SystemTime,
}

impl DirTime {
    fn capture(path: &Path) -> Option<Self> {
        let metadata = fs::metadata(path).ok()?;
        Some(Self {
            path: path.to_owned(),
            accessed: metadata.accessed().ok()?,
            modified: metadata.modified().ok()?,
        })
    }

    fn restore(&self) {
        let Ok(file) = File::open(&self.path) else {
            return;
        };
        let times = FileTimes::new()
            .set_accessed(self.accessed)
            .set_modified(self.modified);
        if let Err(error) = file.set_times(times) {
            tracing::warn!(path = %self.path.display(), %error, "cannot set the folder time");
        }
    }
}

pub(crate) struct Planned {
    ops: Vec<Op>,
    times: Vec<DirTime>,
}

impl Planned {
    fn new() -> Self {
        Self {
            ops: Vec::new(),
            times: Vec::new(),
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.ops.is_empty()
    }

    fn keep_time(&mut self, path: &Path) {
        if let Some(time) = DirTime::capture(path) {
            self.times.push(time);
        }
    }

    pub(crate) fn apply(self, files: &FilesLock) -> Result<(), Error> {
        let mut result = Ok(());
        for op in self.ops {
            let done = match op {
                Op::CreateDir(path) if path.exists() => Ok(()),
                Op::CreateDir(path) => files
                    .create_dir(&path)
                    .map_err(|error| storage(&path, &error)),
                Op::Write { path, bytes } => files
                    .replace(&path, &bytes)
                    .map_err(|error| storage(&path, &error)),
                Op::Delete(path) if fs::symlink_metadata(&path).is_err() => Ok(()),
                Op::Delete(path) => files.delete(&path).map_err(|error| storage(&path, &error)),
                Op::RemoveTree(path) if fs::symlink_metadata(&path).is_err() => Ok(()),
                Op::RemoveTree(path) => files
                    .remove_tree(&path)
                    .map_err(|error| storage(&path, &error)),
                Op::RemoveSongOriginals {
                    pack_dir,
                    relative_dir,
                } => remove_song_originals(files, &pack_dir, &relative_dir)
                    .map_err(|error| storage(&hidden_dir(&pack_dir), &error)),
            };
            if let Err(error) = done {
                result = Err(error);
                break;
            }
        }
        for time in self.times {
            time.restore();
        }
        result
    }
}

fn file_changed(path: &Path) -> Error {
    error::file_changed(path)
}

fn invalid_simfile(path: &Path, what: &str) -> Error {
    let file = path.display().to_string();
    error::blocked_by_problem(problems::invalid_file(&file, what))
}

fn read_file(path: &Path) -> Result<Vec<u8>, Error> {
    fs::read(path).map_err(|error| storage(path, &error))
}

fn append_correct_song(planned: &mut Planned, song: &Song) -> Result<(), Error> {
    let Some(files) = list(&song.dir).map_err(|error| storage(&song.dir, &error))? else {
        return Ok(());
    };
    for present in files {
        let Some(name) = present.file_name() else {
            continue;
        };
        if !present.is_file() || !is_simfile(Path::new(name)) {
            continue;
        }
        let relative = song.relative_dir.join(name);
        let original = original_path(&song.pack_dir, &relative);
        let present_bytes = read_file(&present)?;
        let (original_bytes, keep_original) = if original.is_file() {
            (read_file(&original)?, false)
        } else {
            (present_bytes.clone(), true)
        };
        if original.is_file() && present_bytes != original_bytes {
            continue;
        }
        let corrected = move_offsets(&original_bytes, -ITG_OFFSET_SECONDS).map_err(|error| {
            invalid_simfile(
                &present,
                &format!("has an offset that cannot be corrected: {error}."),
            )
        })?;
        if keep_original {
            if let Some(parent) = original.parent() {
                planned.ops.push(Op::CreateDir(parent.to_owned()));
            }
            planned.ops.push(Op::Write {
                path: original,
                bytes: original_bytes,
            });
        }
        planned.ops.push(Op::Write {
            path: present,
            bytes: corrected,
        });
    }
    Ok(())
}

fn pack_ini_paths(pack_dir: &Path) -> Result<(Option<PathBuf>, Option<PathBuf>), Error> {
    let present = child(pack_dir, "Pack.ini").map_err(|error| storage(pack_dir, &error))?;
    let hidden = hidden_dir(pack_dir);
    let original = child(&hidden, "Pack.ini").map_err(|error| storage(&hidden, &error))?;
    Ok((present, original))
}

fn append_pack_ini(
    planned: &mut Planned,
    pack_dir: &Path,
    values: &[(&'static str, String)],
) -> Result<(), Error> {
    if values.is_empty() {
        return Ok(());
    }
    let (present, original) = pack_ini_paths(pack_dir)?;
    let present_bytes = match &present {
        Some(path) => read_file(path)?,
        None => Vec::new(),
    };
    let new_bytes = edit_pack_ini(&present_bytes, values);
    if new_bytes == present_bytes {
        return Ok(());
    }
    let target = present.unwrap_or_else(|| pack_dir.join("Pack.ini"));
    if original.is_none() {
        if !hidden_dir(pack_dir).exists() {
            planned.ops.push(Op::CreateDir(hidden_dir(pack_dir)));
        }
        let name = target
            .file_name()
            .unwrap_or_else(|| std::ffi::OsStr::new("Pack.ini"));
        planned.ops.push(Op::Write {
            path: hidden_dir(pack_dir).join(name),
            bytes: present_bytes,
        });
    }
    planned.ops.push(Op::Write {
        path: target,
        bytes: new_bytes,
    });
    Ok(())
}

fn append_restore_pack_ini(planned: &mut Planned, pack_dir: &Path) -> Result<(), Error> {
    let (present, original) = pack_ini_paths(pack_dir)?;
    let Some(original) = original else {
        return Ok(());
    };
    let original_bytes = read_file(&original)?;
    if original_bytes.is_empty() {
        if let Some(present) = present {
            planned.ops.push(Op::Delete(present));
        }
        return Ok(());
    }
    let target = present.unwrap_or_else(|| {
        let name = original
            .file_name()
            .unwrap_or_else(|| std::ffi::OsStr::new("Pack.ini"));
        pack_dir.join(name)
    });
    if fs::read(&target).ok().as_deref() != Some(original_bytes.as_slice()) {
        planned.ops.push(Op::Write {
            path: target,
            bytes: original_bytes,
        });
    }
    Ok(())
}

fn append_restore_file(
    planned: &mut Planned,
    present: &Path,
    original: &Path,
    force: bool,
) -> Result<(), Error> {
    if !present.parent().is_some_and(Path::is_dir) {
        return Ok(());
    }
    let original_bytes = read_file(original)?;
    let present_bytes = fs::read(present).ok();
    if !force
        && let Some(present_bytes) = &present_bytes
        && present_bytes != &original_bytes
    {
        let corrected = move_offsets(&original_bytes, -ITG_OFFSET_SECONDS).map_err(|error| {
            invalid_simfile(
                original,
                &format!("has an offset that cannot be corrected: {error}."),
            )
        })?;
        if present_bytes != &corrected {
            return Err(file_changed(present));
        }
    }
    if present_bytes.as_deref() != Some(original_bytes.as_slice()) {
        if let Some(parent) = present.parent() {
            planned.keep_time(parent);
        }
        planned.ops.push(Op::Write {
            path: present.to_owned(),
            bytes: original_bytes,
        });
    }
    Ok(())
}

fn append_restore_originals(
    planned: &mut Planned,
    pack_dir: &Path,
    dir: &Path,
    relative: &Path,
    force: bool,
) -> Result<(), Error> {
    let Some(entries) = list(dir).map_err(|error| storage(dir, &error))? else {
        return Ok(());
    };
    for entry in entries {
        let Some(name) = entry.file_name() else {
            continue;
        };
        let relative = relative.join(name);
        if entry.is_dir() {
            append_restore_originals(planned, pack_dir, &entry, &relative, force)?;
        } else if entry.is_file() && is_simfile(Path::new(name)) {
            let present = pack_dir.join(&relative);
            append_restore_file(planned, &present, &entry, force)?;
        }
    }
    Ok(())
}

fn append_remove_song_originals(planned: &mut Planned, song: &Song) {
    if fs::symlink_metadata(hidden_dir(&song.pack_dir)).is_ok() {
        planned.ops.push(Op::RemoveSongOriginals {
            pack_dir: song.pack_dir.clone(),
            relative_dir: song.relative_dir.clone(),
        });
    }
}

fn keep_layout_times(planned: &mut Planned, layout: &Layout) {
    if planned.is_empty() {
        return;
    }
    planned.keep_time(&layout.pack_dir);
    for song in &layout.songs {
        planned.keep_time(&song.dir);
    }
}

/// Plans `UpdatePack`: writes only the named fields into `Pack.ini`.
pub(crate) fn plan_update_pack(
    layout: &Layout,
    new: &Pack,
    fields: &[String],
) -> Result<Planned, Error> {
    ensure_writable(&layout.folders)?;
    let has = |name: &str| fields.iter().any(|field| field == name);
    let mut values = Vec::new();
    if has("display_name") {
        values.push(("DisplayTitle", new.display_name.clone().unwrap_or_default()));
    }
    if has("series_display_name") {
        values.push((
            "Series",
            new.series_display_name.clone().unwrap_or_default(),
        ));
    }
    if has("year") {
        values.push(("Year", new.year.map_or_default(|year| year.to_string())));
    }
    let mut planned = Planned::new();
    append_pack_ini(&mut planned, &layout.pack_dir, &values)?;
    keep_layout_times(&mut planned, layout);
    Ok(planned)
}

fn plan_correct(layout: &Layout, pack_ini: bool) -> Result<Planned, Error> {
    ensure_writable(&layout.folders)?;
    let mut planned = Planned::new();
    for song in &layout.songs {
        append_correct_song(&mut planned, song)?;
    }
    if pack_ini {
        append_pack_ini(
            &mut planned,
            &layout.pack_dir,
            &[("SyncOffset", "NULL".to_owned())],
        )?;
    }
    keep_layout_times(&mut planned, layout);
    Ok(planned)
}

/// Plans `CorrectPackSync`: every song first, then `Pack.ini`.
pub(crate) fn plan_correct_pack(layout: &Layout) -> Result<Planned, Error> {
    plan_correct(layout, true)
}

/// Plans `CorrectSongSync`: all simfiles of one song.
pub(crate) fn plan_correct_song(layout: &Layout) -> Result<Planned, Error> {
    plan_correct(layout, false)
}

/// Plans `RestorePack`: `Pack.ini` first, then every simfile, then the kept folders.
pub(crate) fn plan_restore_pack(layout: &Layout, force: bool) -> Result<Planned, Error> {
    ensure_writable(&layout.folders)?;
    let mut pack_dirs = vec![layout.pack_dir.clone()];
    for song in &layout.songs {
        if !pack_dirs.contains(&song.pack_dir) {
            pack_dirs.push(song.pack_dir.clone());
        }
    }
    let mut planned = Planned::new();
    for pack_dir in &pack_dirs {
        append_restore_pack_ini(&mut planned, pack_dir)?;
    }
    for pack_dir in &pack_dirs {
        let hidden = hidden_dir(pack_dir);
        append_restore_originals(&mut planned, pack_dir, &hidden, Path::new(""), force)?;
    }
    for pack_dir in &pack_dirs {
        let hidden = hidden_dir(pack_dir);
        if fs::symlink_metadata(&hidden).is_ok() {
            planned.ops.push(Op::RemoveTree(hidden));
        }
    }
    if !planned.is_empty() {
        for pack_dir in &pack_dirs {
            planned.keep_time(pack_dir);
        }
    }
    keep_layout_times(&mut planned, layout);
    Ok(planned)
}

/// Plans `RestoreSong`: its simfiles, then its kept folder.
pub(crate) fn plan_restore_song(layout: &Layout, force: bool) -> Result<Planned, Error> {
    ensure_writable(&layout.folders)?;
    let mut planned = Planned::new();
    for song in &layout.songs {
        let hidden = hidden_dir(&song.pack_dir);
        let original_dir = hidden.join(&song.relative_dir);
        append_restore_originals(
            &mut planned,
            &song.pack_dir,
            &original_dir,
            &song.relative_dir,
            force,
        )?;
        append_remove_song_originals(&mut planned, song);
    }
    keep_layout_times(&mut planned, layout);
    Ok(planned)
}

/// Deletes the originals of one song: its folder, then `._grooverr` if it is empty.
///
/// # Errors
///
/// If a folder cannot be used.
pub(crate) fn remove_song_originals(
    files: &FilesLock,
    pack_dir: &Path,
    relative_dir: &Path,
) -> io::Result<()> {
    let hidden = hidden_dir(pack_dir);
    let song_original = hidden.join(relative_dir);
    if fs::symlink_metadata(&song_original).is_ok() {
        files.remove_tree(&song_original)?;
    }
    if fs::read_dir(&hidden).is_ok_and(|mut entries| entries.next().is_none()) {
        files.remove_tree(&hidden)?;
    }
    Ok(())
}
