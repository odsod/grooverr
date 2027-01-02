//! Where the originals of corrected files are kept, and how to correct and restore them (ADR-0004).
//!
//! Only this module knows where originals are: `<Pack>/._grooverr/<path of the file in the pack>`. The original of a file that
//! Grooverr made is empty.

use std::{
    collections::HashMap,
    fs::{self, File, FileTimes},
    io,
    path::{Path, PathBuf},
    time::SystemTime,
};

use grooverr_core::id::sha256;
use grooverr_deadsync::{
    correct::{
        ITG_OFFSET_SECONDS, differ_only_in_offsets, edit_pack_ini, is_simfile, move_offsets,
        offset_in, series_in,
    },
    dwi::{Converted, convert},
    scan::song_simfile,
    series::split,
    song::ReadError,
};
use grooverr_proto::v1::{Pack, Problem, Sync, problem::Reason};
use rusqlite::{Connection, OptionalExtension};

use crate::server::{
    error::{self, Error},
    files::{FilesLock, check_writable, child, list},
    problems,
};

const HIDDEN: &str = "._grooverr";
/// Beside the originals of a song: how much we moved its offsets. Without it, a change of the game looks like ours.
const MOVED: &str = "moved-offset.json";
/// How the name of a banner starts that is ours. Its hash follows, so another image is another file.
const BANNER: &str = "grooverr-banner-";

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

/// What Grooverr did to a simfile.
pub(crate) struct SongState {
    /// An original is kept.
    pub original: bool,
    /// The file differs from it.
    pub corrected: bool,
}

pub(crate) fn song_state(pack_dir: &Path, relative_simfile: &Path, present: &Path) -> SongState {
    let original = original_path(pack_dir, relative_simfile);
    let kept = original.is_file();
    let corrected = kept && is_corrected(present, &original);
    SongState {
        original: kept,
        corrected,
    }
}

/// The simfile without a correction of its sync: its original, or what we made of the `.dwi` beside it.
fn uncorrected(present: &Path, original: &Path) -> Result<Vec<u8>, Error> {
    let bytes = read_file(original)?;
    if !bytes.is_empty() {
        return Ok(bytes);
    }
    let made = convert(present.parent().unwrap_or(present));
    let made = made.map_err(|error| error::blocked_by_problem(not_converted(present, &error)))?;
    Ok(made.content)
}

fn not_converted(file: &Path, error: &ReadError) -> Problem {
    let file = file.display().to_string();
    Problem {
        file: Some(file),
        ..problems::new(Reason::INVALID_FILE, format!("{error}."))
    }
}

fn storage(path: &Path, error: &io::Error) -> Error {
    error::storage_failed(path, error)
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
    /// The directory of its song folder.
    pub root: PathBuf,
    pub pack_dir: PathBuf,
    pub songs: Vec<Song>,
}

fn song_layout(root: &Path, place: &str) -> Song {
    let place = Path::new(place);
    let parent = place.parent().unwrap_or_else(|| Path::new(""));
    Song {
        dir: root.join(place),
        pack_dir: root.join(parent),
        relative_dir: place.strip_prefix(parent).unwrap_or(place).to_path_buf(),
    }
}

/// Reads what is needed to change all files of a pack.
pub(crate) fn load_pack(conn: &Connection, pack_path: &str) -> Result<Layout, Error> {
    let sql = "SELECT pack.id, pack.place, song_folder.directory
        FROM pack JOIN song_folder ON song_folder.path = pack.song_folder WHERE pack.path = ?";
    let row = conn.query_row(sql, [pack_path], |row| {
        let root = PathBuf::from(row.get::<_, String>(2)?);
        Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?, root))
    });
    let (id, place, root) = row.optional()?.ok_or_else(|| error::not_found(pack_path))?;
    let mut songs = conn.prepare("SELECT place FROM song WHERE pack = ? ORDER BY path")?;
    let songs = songs.query_map([id], |row| {
        Ok(song_layout(&root, &row.get::<_, String>(0)?))
    })?;
    Ok(Layout {
        path: pack_path.to_owned(),
        pack_dir: root.join(place),
        songs: songs.collect::<Result<_, _>>()?,
        root,
    })
}

/// Reads what is needed to change the files of one song.
pub(crate) fn load_song(conn: &Connection, song_path: &str) -> Result<Layout, Error> {
    let sql = "SELECT pack.path, song.place, song_folder.directory FROM song JOIN pack ON pack.id = song.pack
        JOIN song_folder ON song_folder.path = pack.song_folder WHERE song.path = ?";
    let row = conn.query_row(sql, [song_path], |row| {
        let root = PathBuf::from(row.get::<_, String>(2)?);
        Ok((row.get(0)?, row.get::<_, String>(1)?, root))
    });
    let (path, place, root) = row.optional()?.ok_or_else(|| error::not_found(song_path))?;
    let song = song_layout(&root, &place);
    Ok(Layout {
        path,
        root,
        pack_dir: song.pack_dir.clone(),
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

impl Op {
    /// What takes it back, from how the files are now. Nothing if that is not possible.
    fn undo(&self) -> Option<Self> {
        match self {
            Self::CreateDir(path) if path.exists() => Some(Self::CreateDir(path.clone())),
            Self::CreateDir(path) => Some(Self::RemoveTree(path.clone())),
            Self::Write { path, .. } | Self::Delete(path) => match fs::read(path) {
                Ok(bytes) => Some(Self::Write {
                    path: path.clone(),
                    bytes,
                }),
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    Some(Self::Delete(path.clone()))
                }
                Err(_) => None,
            },
            Self::RemoveTree(_) | Self::RemoveSongOriginals { .. } => None,
        }
    }

    fn run(self, files: &FilesLock) -> Result<(), Error> {
        match self {
            Self::CreateDir(path) if path.exists() => Ok(()),
            Self::CreateDir(path) => files
                .create_dir(&path)
                .map_err(|error| storage(&path, &error)),
            Self::Write { path, bytes } => files
                .replace(&path, &bytes)
                .map_err(|error| storage(&path, &error)),
            Self::Delete(path) => files.delete(&path).map_err(|error| storage(&path, &error)),
            Self::RemoveTree(path) if fs::symlink_metadata(&path).is_err() => Ok(()),
            Self::RemoveTree(path) => files
                .remove_tree(&path)
                .map_err(|error| storage(&path, &error)),
            Self::RemoveSongOriginals {
                pack_dir,
                relative_dir,
            } => remove_song_originals(files, &pack_dir, &relative_dir)
                .map_err(|error| storage(&hidden_dir(&pack_dir), &error)),
        }
    }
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
    pub(crate) fn new() -> Self {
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

    /// Does all of it. If a step fails, those before it are taken back.
    pub(crate) fn apply(mut self, files: &FilesLock) -> Result<(), Error> {
        // They cannot be taken back, so all else must be done before the first one.
        self.ops
            .sort_by_key(|op| matches!(op, Op::RemoveTree(_) | Op::RemoveSongOriginals { .. }));
        let mut result = Ok(());
        let mut undo = Vec::<Op>::new();
        for op in self.ops {
            let back = op.undo();
            if back.is_none() {
                // Without the originals there is no way back, only forward with the same call again.
                undo.clear();
            }
            if let Err(error) = op.run(files) {
                // It ends at the first one that fails, such as on a full disk. An original was written before its file was
                // changed, so it only goes away when the file is back.
                let failed = undo
                    .into_iter()
                    .rev()
                    .find_map(|back| back.run(files).err());
                if let Some(error) = failed {
                    tracing::warn!(?error, "cannot take back a change");
                }
                result = Err(error);
                break;
            }
            undo.extend(back);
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

/// A simfile of a song, as it is now.
struct Simfile {
    present: PathBuf,
    bytes: Vec<u8>,
    original: PathBuf,
    /// Its original, or what we made of the `.dwi`. Without one, the file is as its maker wrote it.
    uncorrected: Option<Vec<u8>>,
}

impl Simfile {
    /// As its maker wrote it.
    fn first(&self) -> &[u8] {
        self.uncorrected.as_ref().unwrap_or(&self.bytes)
    }
}

/// The simfiles that a game can read. An empty file has no sync, and an empty original would say that we made the file.
fn simfiles(song: &Song) -> Result<Vec<Simfile>, Error> {
    let files = list(&song.dir).map_err(|error| storage(&song.dir, &error))?;
    let mut simfiles = Vec::new();
    for present in files.into_iter().flatten() {
        let Some(name) = present.file_name() else {
            continue;
        };
        if !present.is_file() || !is_simfile(Path::new(name)) {
            continue;
        }
        let original = original_path(&song.pack_dir, &song.relative_dir.join(name));
        let bytes = read_file(&present)?;
        if bytes.is_empty() {
            continue;
        }
        let kept = if original.is_file() {
            Some(uncorrected(&present, &original)?)
        } else {
            None
        };
        simfiles.push(Simfile {
            present,
            bytes,
            original,
            uncorrected: kept,
        });
    }
    Ok(simfiles)
}

/// Writes another offset into all simfiles of a song, or without one, that of its maker.
///
/// It starts from the original, so only the last of two corrections counts. If a person changed more than the offset since then, it
/// starts from their file, and keeps their work.
fn append_offset(planned: &mut Planned, song: &Song, offset: Option<f64>) -> Result<(), Error> {
    let simfiles = simfiles(song)?;
    let main = song_simfile(&song.dir);
    let Some(main) = simfiles
        .iter()
        .find(|file| Some(&file.present) == main.as_ref())
    else {
        return Err(invalid_simfile(
            &song.dir,
            "has no simfile that the game reads. If it has a `.dwi`, ConvertSong makes one of it.",
        ));
    };
    let first_offset = offset_of(&main.present, main.first())?;
    let offset = offset.unwrap_or(first_offset);
    let moved = seconds_between(first_offset, offset);
    let moved_now = seconds_between(offset_of(&main.present, &main.bytes)?, offset);
    let mut ops = Vec::new();
    for file in &simfiles {
        let (base, seconds) = if differ_only_in_offsets(&file.bytes, file.first()) {
            (file.first(), moved)
        } else {
            (file.bytes.as_slice(), moved_now)
        };
        let corrected = if seconds == 0.0 {
            base.to_vec()
        } else {
            move_offsets(base, seconds).map_err(|error| {
                let what = format!("has an offset that cannot be corrected: {error}.");
                invalid_simfile(&file.present, &what)
            })?
        };
        if corrected == file.bytes {
            continue;
        }
        if file.uncorrected.is_none() {
            let dir = file.original.parent().unwrap_or(&file.original);
            ops.push(Op::CreateDir(dir.to_owned()));
            ops.push(Op::Write {
                path: file.original.clone(),
                bytes: file.bytes.clone(),
            });
        }
        ops.push(Op::Write {
            path: file.present.clone(),
            bytes: corrected,
        });
    }
    let is_kept = !ops.is_empty() || simfiles.iter().any(|file| file.uncorrected.is_some());
    let original_dir = original_path(&song.pack_dir, &song.relative_dir);
    let record = original_dir.join(MOVED);
    if is_kept && moved == 0.0 {
        ops.push(Op::Delete(record));
    } else if is_kept && moved_seconds(&original_dir) != Some(moved) {
        // Before the simfiles, so that a restore knows the new ones.
        let text = format!(
            "{}
",
            serde_json::json!({ "moved_seconds": moved })
        );
        planned.ops.push(Op::CreateDir(original_dir));
        planned.ops.push(Op::Write {
            path: record,
            bytes: text.into_bytes(),
        });
    }
    planned.ops.extend(ops);
    Ok(())
}

fn offset_of(file: &Path, simfile: &[u8]) -> Result<f64, Error> {
    let extension = file.extension().unwrap_or_default().to_string_lossy();
    offset_in(simfile, &extension).map_err(|error| invalid_simfile(file, &format!("{error}.")))
}

/// What to add to an offset. A file has whole milliseconds, so less than half of one is nothing.
#[expect(
    clippy::cast_possible_truncation,
    reason = "DeadSync has offsets as `f32`"
)]
fn seconds_between(from: f64, to: f64) -> f32 {
    let seconds = (to - from) as f32;
    if seconds.abs() < 0.000_5 {
        0.0
    } else {
        seconds
    }
}

/// How much we moved the offsets of a song, by the folder with its originals. Nothing if no file says so.
#[expect(clippy::cast_possible_truncation, reason = "it was an `f32`")]
fn moved_seconds(original_dir: &Path) -> Option<f32> {
    let record = fs::read(original_dir.join(MOVED)).ok()?;
    let record = serde_json::from_slice::<serde_json::Value>(&record).ok()?;
    Some(record.get("moved_seconds")?.as_f64()? as f32)
}

fn pack_ini_paths(pack_dir: &Path) -> Result<(Option<PathBuf>, Option<PathBuf>), Error> {
    let present = child(pack_dir, "Pack.ini").map_err(|error| storage(pack_dir, &error))?;
    let hidden = hidden_dir(pack_dir);
    let original = child(&hidden, "Pack.ini").map_err(|error| storage(&hidden, &error))?;
    Ok((present, original))
}

/// Says if the new file differs from its original, or nothing if the file stays as it is.
fn append_pack_ini(
    planned: &mut Planned,
    pack_dir: &Path,
    values: &[(&'static str, String)],
) -> Result<Option<bool>, Error> {
    if values.is_empty() {
        return Ok(None);
    }
    let (present, original) = pack_ini_paths(pack_dir)?;
    let present_bytes = match &present {
        Some(path) => read_file(path)?,
        None => Vec::new(),
    };
    let new_bytes = edit_pack_ini(&present_bytes, values);
    if new_bytes == present_bytes {
        return Ok(None);
    }
    let target = present.unwrap_or_else(|| pack_dir.join("Pack.ini"));
    let corrected = match &original {
        Some(original) => read_file(original)? != new_bytes,
        None => true,
    };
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
    Ok(Some(corrected))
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
        // If the `.dwi` is gone, the file is all that is left of the song.
        let Ok(uncorrected) = uncorrected(present, original) else {
            return Err(file_changed(present));
        };
        // Before there was a record, we only took this much off.
        let moved = original.parent().and_then(moved_seconds);
        let corrected =
            move_offsets(&uncorrected, moved.unwrap_or(-ITG_OFFSET_SECONDS)).map_err(|error| {
                invalid_simfile(
                    original,
                    &format!("has an offset that cannot be corrected: {error}."),
                )
            })?;
        if present_bytes != &uncorrected && present_bytes != &corrected {
            return Err(file_changed(present));
        }
    }
    if original_bytes.is_empty() {
        if present_bytes.is_some() {
            planned.ops.push(Op::Delete(present.to_owned()));
        }
        return Ok(());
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

/// Adds an `UpdatePack` to a plan: writes only the named fields into `Pack.ini`. Gives what [`append_pack_ini`] gives.
pub(crate) fn append_update_pack(
    planned: &mut Planned,
    layout: &Layout,
    new: &Pack,
    fields: &[String],
) -> Result<Option<bool>, Error> {
    check_layout(layout)?;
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
    if has("sort_title") {
        values.push(("SortTitle", new.sort_title.clone().unwrap_or_default()));
    }
    if has("year") {
        values.push(("Year", new.year.map_or_default(|year| year.to_string())));
    }
    if has("sync") {
        let sync = match new.sync.and_then(|sync| sync.as_known()) {
            Some(Sync::NULL_SYNC) => "NULL",
            Some(Sync::ITG_SYNC) => "ITG",
            _ => "",
        };
        values.push(("SyncOffset", sync.to_owned()));
    }
    let corrected = append_pack_ini(planned, &layout.pack_dir, &values)?;
    if corrected.is_some() {
        keep_layout_times(planned, layout);
    }
    Ok(corrected)
}

/// Plans `UploadPackBanner`: our image as a new file, and its name in `Pack.ini`. Its original is an empty file, as for a new `Pack.ini`.
pub(crate) fn plan_banner(
    layout: &Layout,
    image: Vec<u8>,
    extension: &str,
) -> Result<Planned, Error> {
    check_layout(layout)?;
    let mut planned = Planned::new();
    let pack_dir = &layout.pack_dir;
    let hash = sha256(&image);
    let name = format!("{BANNER}{}.{extension}", &hash[..8]);
    let banner = pack_dir.join(&name);
    if !banner.exists() {
        planned.ops.push(Op::CreateDir(hidden_dir(pack_dir)));
        planned.ops.push(Op::Write {
            path: original_path(pack_dir, Path::new(&name)),
            bytes: Vec::new(),
        });
        planned.ops.push(Op::Write {
            path: banner.clone(),
            bytes: image,
        });
    }
    append_pack_ini(&mut planned, pack_dir, &[("Banner", name)])?;
    for (old, original) in own_banners(pack_dir)? {
        if old != banner {
            planned.ops.extend([Op::Delete(old), Op::Delete(original)]);
        }
    }
    keep_layout_times(&mut planned, layout);
    Ok(planned)
}

/// The banners that we put into a pack, each with its original.
fn own_banners(pack_dir: &Path) -> Result<Vec<(PathBuf, PathBuf)>, Error> {
    let hidden = hidden_dir(pack_dir);
    let originals = list(&hidden).map_err(|error| storage(&hidden, &error))?;
    let banners = originals.into_iter().flatten().filter_map(|original| {
        let name = original.file_name()?.to_str()?;
        name.starts_with(BANNER)
            .then(|| (pack_dir.join(name), original.clone()))
    });
    Ok(banners.collect())
}

/// Plans `OrderSeries`: writes the text of its series into the `Pack.ini` of each pack, in this order.
pub(crate) fn plan_series(packs: &[(PathBuf, String)]) -> Result<Planned, Error> {
    let mut planned = Planned::new();
    for (pack_dir, series) in packs {
        check_writable(pack_dir)?;
        append_pack_ini(&mut planned, pack_dir, &[("Series", series.clone())])?;
        planned.keep_time(pack_dir);
    }
    Ok(planned)
}

/// Plans what a new pack needs to be in a series that has a place.
pub(crate) fn plan_new_pack(
    pack_dir: &Path,
    series_texts: &HashMap<String, String>,
) -> Result<Planned, Error> {
    let mut planned = Planned::new();
    if let (Some(pack_ini), _) = pack_ini_paths(pack_dir)? {
        let bytes = read_file(&pack_ini)?;
        let text = series_in(&bytes).and_then(|series| series_texts.get(split(series).1));
        if let Some(text) = text {
            append_pack_ini(&mut planned, pack_dir, &[("Series", text.clone())])?;
        }
    }
    Ok(planned)
}

/// Plans `UpdateSong` for some songs, each with its new offset, or without one, that of its maker.
pub(crate) fn plan_offsets(songs: &[(Layout, Option<f64>)]) -> Result<Planned, Error> {
    let mut planned = Planned::new();
    for (layout, offset) in songs {
        check_layout(layout)?;
        for song in &layout.songs {
            append_offset(&mut planned, song, *offset)?;
        }
        keep_layout_times(&mut planned, layout);
    }
    Ok(planned)
}

/// Plans `ConvertSong`: an `.sm` beside its `.dwi`. A song that the game can read already stays as it is.
pub(crate) fn plan_convert_song(layout: &Layout) -> Result<Planned, Error> {
    check_layout(layout)?;
    let mut planned = Planned::new();
    for song in &layout.songs {
        append_convert_song(&mut planned, song)
            .map_err(|error| error::blocked_by_problem(not_converted(&song.dir, &error)))?;
    }
    keep_layout_times(&mut planned, layout);
    Ok(planned)
}

/// Plans `ConvertPack`: the same for each song that can be converted. The others have a problem that says why not.
pub(crate) fn plan_convert_pack(layout: &Layout) -> Result<Planned, Error> {
    check_layout(layout)?;
    let mut planned = Planned::new();
    for song in &layout.songs {
        if let Err(error) = append_convert_song(&mut planned, song) {
            tracing::debug!(%error, "a song stays as it is");
        }
    }
    keep_layout_times(&mut planned, layout);
    Ok(planned)
}

/// Plans the same for the songs of a pack that is not in the library yet. If the game could then play none of them, it gives the
/// reason of the first one.
pub(crate) fn plan_convert_new(pack_dir: &Path, songs: &[String]) -> Result<Planned, ReadError> {
    let mut planned = Planned::new();
    let mut can_play = false;
    let mut first_error = None;
    for name in songs {
        let song = Song {
            dir: pack_dir.join(name),
            pack_dir: pack_dir.to_owned(),
            relative_dir: PathBuf::from(name),
        };
        match append_convert_song(&mut planned, &song) {
            Ok(()) => can_play = true,
            Err(error) => first_error = first_error.or(Some(error)),
        }
    }
    match first_error {
        Some(error) if !can_play => Err(error),
        _ => Ok(planned),
    }
}

fn append_convert_song(planned: &mut Planned, song: &Song) -> Result<(), ReadError> {
    if song_simfile(&song.dir).is_some() {
        return Ok(());
    }
    let Converted { simfile, content } = convert(&song.dir)?;
    let name = simfile.file_name().unwrap_or_default();
    let original = original_path(&song.pack_dir, &song.relative_dir.join(name));
    let original_dir = original.parent().unwrap_or(&original).to_owned();
    planned.ops.extend([
        Op::CreateDir(original_dir),
        Op::Write {
            path: original,
            bytes: Vec::new(),
        },
        Op::Write {
            path: simfile,
            bytes: content,
        },
    ]);
    Ok(())
}

fn check_layout(layout: &Layout) -> Result<(), Error> {
    for directory in [&layout.root, &layout.pack_dir] {
        check_writable(directory)?;
    }
    Ok(())
}

/// Plans `RestorePack` for some packs, each with its `force`.
pub(crate) fn plan_restore_packs(layouts: &[(Layout, bool)]) -> Result<Planned, Error> {
    let mut planned = Planned::new();
    for (layout, force) in layouts {
        append_restore_pack(&mut planned, layout, *force)?;
    }
    Ok(planned)
}

/// `Pack.ini` first, then every simfile, then the kept folders.
fn append_restore_pack(planned: &mut Planned, layout: &Layout, force: bool) -> Result<(), Error> {
    check_layout(layout)?;
    let mut pack_dirs = vec![layout.pack_dir.clone()];
    for song in &layout.songs {
        if !pack_dirs.contains(&song.pack_dir) {
            pack_dirs.push(song.pack_dir.clone());
        }
    }
    for pack_dir in &pack_dirs {
        append_restore_pack_ini(planned, pack_dir)?;
        let banners = own_banners(pack_dir)?.into_iter();
        planned
            .ops
            .extend(banners.map(|(banner, _)| Op::Delete(banner)));
    }
    for pack_dir in &pack_dirs {
        let hidden = hidden_dir(pack_dir);
        append_restore_originals(planned, pack_dir, &hidden, Path::new(""), force)?;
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
    keep_layout_times(planned, layout);
    Ok(())
}

/// Plans `RestoreSong` for some songs, each with its `force`.
pub(crate) fn plan_restore_songs(layouts: &[(Layout, bool)]) -> Result<Planned, Error> {
    let mut planned = Planned::new();
    for (layout, force) in layouts {
        append_restore_song(&mut planned, layout, *force)?;
    }
    Ok(planned)
}

/// Its simfiles, then its kept folder.
fn append_restore_song(planned: &mut Planned, layout: &Layout, force: bool) -> Result<(), Error> {
    check_layout(layout)?;
    for song in &layout.songs {
        let hidden = hidden_dir(&song.pack_dir);
        let original_dir = hidden.join(&song.relative_dir);
        append_restore_originals(
            planned,
            &song.pack_dir,
            &original_dir,
            &song.relative_dir,
            force,
        )?;
        append_remove_song_originals(planned, song);
    }
    keep_layout_times(planned, layout);
    Ok(())
}

/// If this is the folder with the originals of a pack.
pub(crate) fn is_hidden_dir(path: &Path) -> bool {
    path.file_name().is_some_and(|name| name == HIDDEN)
}

/// Moves the originals of one song to another pack, before the song itself follows. What was there is of a song that is gone.
///
/// # Errors
///
/// If a folder cannot be used.
pub(crate) fn move_song_originals(
    files: &FilesLock,
    from_pack: &Path,
    to_pack: &Path,
    relative_dir: &Path,
) -> io::Result<()> {
    remove_song_originals(files, to_pack, relative_dir)?;
    let from = hidden_dir(from_pack).join(relative_dir);
    if !from.exists() {
        return Ok(());
    }
    files.create_dir(&hidden_dir(to_pack))?;
    files.rename(&from, &hidden_dir(to_pack).join(relative_dir))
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
