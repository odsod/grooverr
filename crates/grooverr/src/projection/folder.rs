//! The files in the folder of a projection: what must be there, what is there, and how one song or pack comes and goes.
//!
//! A song is built in a hidden folder beside the projections and then renamed, so a game never sees a half one (ADR-0025).

use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, Metadata},
    io,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    time::Duration,
};

use grooverr_deadsync::correct::{edit_pack_ini, is_any_simfile, is_simfile, move_offsets};
use grooverr_proto::v1::Problem;

use crate::server::{files::FilesLock, problems};

/// Where songs are built. No projection can have this name. The game looks only into the projections and not beside them, so it
/// needs no name that the game leaves out, as the folder of the downloads in a library does.
const WORKSHOP: &str = ".grooverr";
const PACK_INI: &str = "Pack.ini";

/// All that is in a folder and below it, by the path in the folder.
type Files = BTreeMap<PathBuf, Metadata>;
/// All that must be in a folder and below it, by the path in the folder.
type Wanted = BTreeMap<PathBuf, Want>;

/// What must be in one place.
#[derive(Debug)]
enum Want {
    Folder,
    /// The original, as a hard link or a copy.
    Original(PathBuf, Metadata),
    /// A corrected file.
    Content(Vec<u8>),
}

/// Why a song or a pack is not as asked.
#[derive(Debug)]
pub enum Fault {
    /// It can pass. The folder, and what the system says.
    Storage(PathBuf, io::Error),
    /// Only a person can help.
    Lasting(Box<Problem>),
}

/// A song that must be in the projection.
#[derive(Debug)]
pub struct WantedSong {
    /// The folder of the original.
    pub original: PathBuf,
    /// How far the offsets of all its simfiles move.
    pub offset_seconds: Option<f32>,
}

/// What the songs of a pack share.
#[derive(Debug)]
pub struct WantedPack {
    /// The folder of the original.
    pub original: PathBuf,
    /// The names of the folders in it that are songs.
    pub songs: BTreeSet<String>,
    /// The values that `Pack.ini` must have.
    pub pack_ini: Vec<(&'static str, String)>,
}

/// A pack in the projection.
#[derive(Debug, Default)]
pub struct PresentPack {
    folder: PathBuf,
    songs: BTreeMap<String, Files>,
    shared: Files,
    /// There are simfiles that are in no folder of a song. We put none there, so nothing says that we can delete them.
    pub has_strange_simfile: bool,
}

fn files_in(folder: &Path) -> io::Result<Files> {
    let mut files = Files::new();
    add_files(folder, Path::new(""), &mut files)?;
    Ok(files)
}

/// It follows links, because a person can have some in a library.
fn add_files(folder: &Path, below: &Path, files: &mut Files) -> io::Result<()> {
    for entry in fs::read_dir(folder.join(below))? {
        let file = below.join(entry?.file_name());
        let about = fs::metadata(folder.join(&file))?;
        if about.is_dir() {
            add_files(folder, &file, files)?;
        }
        files.insert(file, about);
    }
    Ok(())
}

/// A simfile that is deeper counts too: then it is something that we do not know, and not a folder of images.
fn has_simfile(files: &Files) -> bool {
    files.keys().any(|file| is_any_simfile(file))
}

/// If the original of a song is there and can be read.
pub fn is_song(folder: &Path) -> bool {
    files_in(folder).is_ok_and(|files| has_simfile(&files))
}

impl WantedSong {
    /// If the projection has all files of the original, with the corrections, and no others.
    pub fn is_in(&self, pack: &PresentPack, name: &str) -> Result<bool, Fault> {
        // The files of the original are only of interest if there is something to compare.
        let Some(present) = pack.songs.get(name) else {
            return Ok(false);
        };
        Ok(are_right(&self.files()?, &pack.folder.join(name), present))
    }

    fn files(&self) -> Result<Wanted, Fault> {
        let storage = |error| Fault::Storage(self.original.clone(), error);
        let files = files_in(&self.original).map_err(storage)?;
        if !has_simfile(&files) {
            return Err(storage(io::Error::other("it has no simfile any more")));
        }
        let mut wanted = Wanted::new();
        for (file, about) in files {
            let full = self.original.join(&file);
            // A simfile in a folder below is not for a game.
            let is_corrected = is_simfile(&file) && file.parent() == Some(Path::new(""));
            let want = match self.offset_seconds {
                _ if about.is_dir() => Want::Folder,
                Some(seconds) if is_corrected => {
                    let content = fs::read(&full).map_err(storage)?;
                    let moved = move_offsets(&content, seconds).map_err(|error| {
                        let file = full.display().to_string();
                        Fault::Lasting(Box::new(problems::invalid_file(&file, &error.to_string())))
                    })?;
                    Want::Content(moved)
                }
                _ => Want::Original(full, about),
            };
            wanted.insert(file, want);
        }
        Ok(wanted)
    }
}

impl WantedPack {
    /// If the projection has all that the songs of the pack share, and nothing else beside the songs.
    pub fn is_in(&self, pack: &PresentPack) -> Result<bool, Fault> {
        // A pack that is not there. One with nothing in it is no different.
        if pack.songs.is_empty() && pack.shared.is_empty() {
            return Ok(false);
        }
        Ok(are_right(&self.files()?, &pack.folder, &pack.shared))
    }

    fn files(&self) -> Result<Wanted, Fault> {
        let storage = |error| Fault::Storage(self.original.clone(), error);
        let shared = list_pack(&self.original, |name| self.songs.contains(name));
        let shared = shared.map_err(storage)?.shared;
        let mut wanted = Wanted::new();
        // It is always a copy. If there are two, DeadSync takes one, and the other is as good as any file.
        let mut ini = (PathBuf::from(PACK_INI), Vec::new());
        for (file, about) in shared {
            let full = self.original.join(&file);
            if about.is_file() && file.as_os_str().eq_ignore_ascii_case(PACK_INI) {
                let content = fs::read(&full).map_err(storage)?;
                ini = (file, content);
                continue;
            }
            let want = if about.is_dir() {
                Want::Folder
            } else {
                Want::Original(full, about)
            };
            wanted.insert(file, want);
        }
        let (file, original) = ini;
        let content = edit_pack_ini(&original, &self.pack_ini);
        if !content.is_empty() {
            wanted.insert(file, Want::Content(content));
        }
        Ok(wanted)
    }
}

impl PresentPack {
    /// The names of the songs in it, also those that nobody asked for.
    pub fn songs(&self) -> impl Iterator<Item = &String> {
        self.songs.keys()
    }
}

/// If something in a pack of a projection can be a song.
pub fn has_song(pack: &Path) -> io::Result<bool> {
    let pack = list_pack(pack, |_| false)?;
    Ok(!pack.songs.is_empty() || pack.has_strange_simfile)
}

/// The packs in a projection, by the name of the folder. A folder that is not there has none.
///
/// What is hidden is not of a game, such as the marks of a tool that syncs files.
pub fn list_projection(folder: &Path) -> io::Result<BTreeMap<String, PresentPack>> {
    let entries = match fs::read_dir(folder) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(BTreeMap::new()),
        entries => entries?,
    };
    let mut packs = BTreeMap::new();
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name().into_string();
        let Ok(name) = name.map_err(drop).and_then(|name| {
            let is_ours = !name.starts_with('.') && entry.path().is_dir();
            is_ours.then_some(name).ok_or(())
        }) else {
            continue;
        };
        packs.insert(name, list_pack(&entry.path(), |_| false)?);
    }
    Ok(packs)
}

/// Lists a pack, without the folders that `is_known` knows as songs.
fn list_pack(folder: &Path, is_known: impl Fn(&str) -> bool) -> io::Result<PresentPack> {
    let mut pack = PresentPack {
        folder: folder.to_owned(),
        ..PresentPack::default()
    };
    for entry in fs::read_dir(folder)? {
        let name = PathBuf::from(entry?.file_name());
        let text = name.to_string_lossy().into_owned();
        if is_known(&text) {
            continue;
        }
        let about = fs::metadata(folder.join(&name))?;
        if !about.is_dir() {
            if is_any_simfile(&name) {
                pack.has_strange_simfile = true;
            } else {
                pack.shared.insert(name, about);
            }
            continue;
        }
        let files = files_in(&folder.join(&name))?;
        if has_simfile(&files) {
            pack.songs.insert(text, files);
        } else {
            let files = files.into_iter();
            pack.shared
                .extend(files.map(|(file, about)| (name.join(file), about)));
            pack.shared.insert(name, about);
        }
    }
    Ok(pack)
}

fn are_right(wanted: &Wanted, folder: &Path, present: &Files) -> bool {
    let same_names = wanted.keys().eq(present.keys());
    let mut pairs = wanted.iter().zip(present.values());
    same_names && pairs.all(|((file, want), there)| is_right(want, &folder.join(file), there))
}

fn is_right(want: &Want, there: &Path, about: &Metadata) -> bool {
    match want {
        Want::Folder => about.is_dir(),
        Want::Content(content) => fs::read(there).is_ok_and(|there| there == *content),
        Want::Original(original, wanted) => {
            let is_link = wanted.ino() == about.ino() && wanted.dev() == about.dev();
            is_link || is_copy(original, wanted, there, about)
        }
    }
}

/// A copy has the size and the time of the original. Some disks keep the time only to 2 seconds, so then the content counts.
fn is_copy(original: &Path, wanted: &Metadata, there: &Path, about: &Metadata) -> bool {
    let (Ok(time), Ok(there_time)) = (wanted.modified(), about.modified()) else {
        return false;
    };
    let apart = time
        .duration_since(there_time)
        .unwrap_or_else(|error| error.duration());
    if !about.is_file() || wanted.len() != about.len() || apart > Duration::from_secs(2) {
        return false;
    }
    apart.is_zero()
        || fs::read(original).is_ok_and(|one| fs::read(there).is_ok_and(|other| one == other))
}

/// Changes the folders of projections, while it has the lock.
pub struct Workshop<'a> {
    files: &'a FilesLock,
    /// Hidden, and on the same disk.
    folder: PathBuf,
}

impl<'a> Workshop<'a> {
    pub fn new(files: &'a FilesLock, projections: &Path) -> Self {
        let folder = projections.join(WORKSHOP);
        Self { files, folder }
    }

    /// Deletes what a stop left.
    pub fn clean(&self) -> Result<(), Fault> {
        self.remove_tree(&self.folder)
    }

    /// Puts a song into its place, in place of the old one if there is one.
    pub fn put_song(&self, song: &WantedSong, place: &Path) -> Result<(), Fault> {
        self.clean()?;
        let built = self.folder.join("new");
        self.create_dir(&built)?;
        for (file, want) in song.files()? {
            self.build(&want, &built.join(file))?;
        }
        self.move_into_place(&built, place)
    }

    /// Takes a song or a pack out, or a complete projection. First as a whole, so that no half one is left.
    pub fn remove(&self, place: &Path) -> Result<(), Fault> {
        self.clean()?;
        self.create_dir(&self.folder)?;
        match self.files.rename(place, &self.folder.join("old")) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                Err(Fault::Storage(place.to_owned(), error))
            }
            _ => self.clean(),
        }
    }

    /// Makes what the songs of a pack share the same as in the original. It does not touch the songs.
    pub fn put_pack(&self, pack: &WantedPack, place: &Path) -> Result<(), Fault> {
        let storage = |error| Fault::Storage(place.to_owned(), error);
        self.create_dir(place)?;
        let wanted = pack.files()?;
        let present = list_pack(place, |_| false).map_err(storage)?.shared;
        // From the end, so that a folder is empty before it goes.
        for (file, about) in present.iter().rev() {
            let is_folder = |want: &Want| matches!(want, Want::Folder);
            if wanted.get(file).map(is_folder) == Some(about.is_dir()) {
                continue;
            }
            let file = place.join(file);
            if about.is_dir() {
                self.remove_tree(&file)?;
            } else {
                self.files.delete(&file).map_err(storage)?;
            }
        }
        for (file, want) in wanted {
            let there = place.join(&file);
            let is_there = present
                .get(&file)
                .is_some_and(|about| is_right(&want, &there, about));
            if is_there {
                continue;
            }
            if let Want::Folder = want {
                self.create_dir(&there)?;
                continue;
            }
            self.clean()?;
            self.create_dir(&self.folder)?;
            let built = self.folder.join("new");
            self.build(&want, &built)?;
            self.move_into_place(&built, &there)?;
        }
        self.clean()
    }

    fn build(&self, want: &Want, built: &Path) -> Result<(), Fault> {
        let (cause, done) = match want {
            Want::Folder => (built, self.files.create_dir(built)),
            Want::Content(content) => (built, self.files.create(built, content)),
            // The original is what the person knows.
            Want::Original(original, _) => {
                (original.as_path(), self.files.link_or_copy(original, built))
            }
        };
        done.map_err(|error| Fault::Storage(cause.to_owned(), error))
    }

    fn move_into_place(&self, built: &Path, place: &Path) -> Result<(), Fault> {
        if let Some(pack) = place.parent() {
            self.create_dir(pack)?;
        }
        let aside = self.folder.join("old");
        let moved = self.files.move_into_place(built, place, &aside);
        moved.map_err(|error| Fault::Storage(place.to_owned(), error))?;
        self.clean()
    }

    fn create_dir(&self, folder: &Path) -> Result<(), Fault> {
        let created = self.files.create_dir(folder);
        created.map_err(|error| Fault::Storage(folder.to_owned(), error))
    }

    fn remove_tree(&self, folder: &Path) -> Result<(), Fault> {
        match self.files.remove_tree(folder) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                Err(Fault::Storage(folder.to_owned(), error))
            }
            _ => Ok(()),
        }
    }
}
