//! Finds the packs and songs in folders, as DeadSync does. It reads `Pack.ini`, and no simfile.

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

use deadsync_chart::SyncPref;
use deadsync_simfile::scan::{PackScan, ScanFailure, SongScan, scan_pack_dirs, scan_song_roots};
use grooverr_proto::v1::{Pack, Sync};
use rssp::assets::resolve_song_assets;

use crate::{
    correct::{text_that_counts, value_of},
    dwi::is_dwi,
};

/// What is in the library.
#[derive(Debug, Default)]
pub struct Scan {
    /// The packs. Two folders whose names differ only in capitals are one pack, with the songs of both.
    pub packs: Vec<PackFolder>,
    /// The folders that DeadSync does not take.
    pub refused: Vec<Refused>,
}

/// A pack on disk.
#[derive(Debug)]
pub struct PackFolder {
    /// What `Pack.ini` and the folders say. All else is not set.
    pub pack: Pack,
    /// The folder. If two folders are one pack, the last one.
    pub folder: PathBuf,
    /// The banner, if there is one.
    pub banner: Option<PathBuf>,
    /// The background, if there is one.
    pub background: Option<PathBuf>,
    /// The songs.
    pub songs: Vec<SongFolder>,
    /// The folders of this pack with songs that are too deep, which DeadSync leaves out. One for each folder.
    pub ignored: Vec<Refused>,
}

/// A song on disk.
#[derive(Debug)]
pub struct SongFolder {
    /// The folder.
    pub folder: PathBuf,
    /// The simfile that DeadSync reads, or a `.dwi` or `.sma` if there is no other. It cannot read those.
    pub simfile: PathBuf,
}

/// A folder that DeadSync does not take, such as a pack that is in two series.
#[derive(Debug)]
pub struct Refused {
    /// The folder.
    pub folder: PathBuf,
    /// Why, for a person.
    pub reason: String,
}

/// The simfile that DeadSync reads in one song folder.
#[must_use]
pub fn song_simfile(folder: &Path) -> Option<PathBuf> {
    rssp::pack::scan_song_dir(folder, rssp::pack::ScanOpt::default())
        .ok()
        .flatten()
        .map(|song| song.simfile)
}

/// If the folder is a song, also with only a format that DeadSync does not read.
#[must_use]
pub fn has_simfile(folder: &Path) -> bool {
    song_simfile(folder).is_some() || unreadable_simfile(folder).is_some()
}

/// Looks through the directory of the library.
///
/// It must be there: one that is missing looks as if it had no songs.
#[must_use]
pub fn scan(directory: &Path) -> Scan {
    let (packs, failures) = scan_song_roots(&[directory.to_owned()]);
    let unreadable = unreadable_packs(directory, &packs, &failures);
    let mut scan = finish(packs, failures);
    let unreadable = unreadable.iter();
    scan.packs
        .extend(unreadable.map(|folder| unreadable_pack(directory, folder)));
    scan
}

/// Looks through some packs of it, with the same rules as [`scan`].
#[must_use]
pub fn scan_packs(directory: &Path, pack_dirs: &[PathBuf]) -> Scan {
    let (packs, failures) = scan_pack_dirs(pack_dirs, &[directory.to_owned()]);
    let failed = failures.iter().map(|failure| &failure.path);
    let known = packs.iter().map(|pack| &pack.dir).chain(failed);
    let known = known.cloned().collect::<HashSet<_>>();
    let mut scan = finish(packs, failures);
    let unreadable = pack_dirs.iter().filter(|folder| !known.contains(*folder));
    let unreadable = unreadable.filter(|folder| has_unreadable_song(folder));
    scan.packs
        .extend(unreadable.map(|folder| unreadable_pack(directory, folder)));
    scan
}

fn finish(mut packs: Vec<PackScan>, failures: Vec<ScanFailure>) -> Scan {
    for pack in &mut packs {
        add_unreadable_songs(pack);
    }
    let failures = failures.into_iter().map(|failure| Refused {
        folder: failure.path,
        reason: failure.error,
    });
    // DeadSync says it in the same way if it takes a pack without some of its songs, and if it does not take it.
    let (mut ignored, refused): (Vec<_>, Vec<_>) =
        failures.partition(|refused| packs.iter().any(|pack| pack.dir == refused.folder));
    let packs = packs
        .into_iter()
        .map(|pack| pack_folder(pack, &mut ignored))
        .collect();
    Scan { packs, refused }
}

/// Adds the songs with only a format that DeadSync does not read. It skips them without a word, and a person must hear why a
/// song is not in the game.
fn add_unreadable_songs(pack: &mut PackScan) {
    let known = pack
        .songs
        .iter()
        .map(|song| song.dir.clone())
        .collect::<HashSet<_>>();
    // A folder that cannot be listed is a failure of the scan already.
    let songs = unreadable_songs(&pack.dir).filter(|song| !known.contains(&song.folder));
    pack.songs.extend(songs.map(|song| SongScan {
        dir: song.folder,
        simfile: song.simfile,
    }));
}

/// The folders of packs with no song that DeadSync reads. It makes no pack of them, also without a word.
fn unreadable_packs(
    directory: &Path,
    packs: &[PackScan],
    failures: &[ScanFailure],
) -> Vec<PathBuf> {
    let songs = packs.iter().flat_map(|pack| &pack.songs);
    let known = packs
        .iter()
        .map(|pack| pack.dir.as_path())
        .chain(songs.filter_map(|song| song.dir.parent()))
        .chain(failures.iter().map(|failure| failure.path.as_path()))
        .collect::<HashSet<_>>();
    // A pack is in the directory, or in the folder of a series.
    let mut unreadable = Vec::new();
    for folder in files_in(directory).filter(|folder| !known.contains(folder.as_path())) {
        if has_unreadable_song(&folder) {
            unreadable.push(folder);
        } else {
            let packs = files_in(&folder).filter(|pack| !known.contains(pack.as_path()));
            unreadable.extend(packs.filter(|pack| has_unreadable_song(pack)));
        }
    }
    unreadable
}

/// What `Pack.ini` and the folders say about it, as DeadSync would if it had one song to read.
fn unreadable_pack(directory: &Path, folder: &Path) -> PackFolder {
    let ini = pack_ini(folder);
    let value =
        |key| value_of(text_that_counts(&ini), key).and_then(|value| not_empty(value.to_owned()));
    let folder_name = file_name(folder);
    let parent = folder.parent().filter(|parent| *parent != directory);
    let series_folder = parent.map(file_name);
    let sync = value("SyncOffset").map(|sync| sync.to_ascii_uppercase());
    let sync = match sync.as_deref() {
        Some("NULL") => Sync::NULL_SYNC,
        Some("ITG") => Sync::ITG_SYNC,
        _ => Sync::SYNC_UNKNOWN,
    };
    let year = value("Year").and_then(|year| year.parse().ok());
    let banner = value("Banner").unwrap_or_default();
    PackFolder {
        pack: Pack {
            display_name: value("DisplayTitle").or_else(|| Some(folder_name.clone())),
            folder_name: Some(folder_name),
            translit_title: value("TranslitTitle"),
            sort_title: value("SortTitle"),
            series_display_name: value("Series").or_else(|| series_folder.clone()),
            series_folder_name: series_folder,
            year: year.filter(|year| *year > 0),
            sync: Some(sync.into()),
            ..Pack::default()
        },
        folder: folder.to_owned(),
        banner: resolve_song_assets(folder, &banner, "").0,
        background: background(folder),
        songs: unreadable_songs(folder).collect(),
        ignored: Vec::new(),
    }
}

fn has_unreadable_song(pack: &Path) -> bool {
    unreadable_songs(pack).next().is_some()
}

fn unreadable_songs(pack: &Path) -> impl Iterator<Item = SongFolder> {
    files_in(pack).filter_map(|folder| {
        let simfile = unreadable_simfile(&folder)?;
        Some(SongFolder { folder, simfile })
    })
}

/// The `.dwi` before an `.sma`, because it can be converted.
fn unreadable_simfile(song: &Path) -> Option<PathBuf> {
    let files = files_in(song);
    let is_sma = |file: &PathBuf| {
        let extension = file.extension();
        extension.is_some_and(|extension| extension.eq_ignore_ascii_case("sma"))
    };
    let files = files.filter(|file| is_dwi(file) || is_sma(file));
    files.min_by_key(|file| (!is_dwi(file), file.clone()))
}

fn files_in(folder: &Path) -> impl Iterator<Item = PathBuf> {
    let entries = fs::read_dir(folder).into_iter().flatten();
    entries.filter_map(|entry| Some(entry.ok()?.path()))
}

fn pack_folder(scan: PackScan, ignored: &mut Vec<Refused>) -> PackFolder {
    let folder_name = scan.group_name;
    let ignored = ignored.extract_if(.., |ignored| {
        file_name(&ignored.folder).eq_ignore_ascii_case(&folder_name)
    });
    let ignored = ignored.collect();
    let series_folder = not_empty(scan.folder_series);
    // DeadSync fills a title that `Pack.ini` does not have with another one.
    let own_title = |title: String| {
        not_empty(title).filter(|title| *title != scan.display_title && *title != folder_name)
    };
    let pack = Pack {
        translit_title: own_title(scan.translit_title),
        sort_title: own_title(scan.sort_title),
        series_display_name: not_empty(scan.series).or_else(|| series_folder.clone()),
        series_folder_name: series_folder,
        display_name: Some(scan.display_title),
        folder_name: Some(folder_name),
        // DeadSync has 0 or less for a pack without a year.
        year: (scan.year > 0).then_some(scan.year),
        sync: Some(sync(scan.sync_pref).into()),
        ..Pack::default()
    };
    let songs = scan.songs.into_iter().map(|song| SongFolder {
        folder: song.dir,
        simfile: song.simfile,
    });
    let background = background(&scan.dir);
    PackFolder {
        pack,
        folder: scan.dir,
        banner: scan.banner_path,
        background,
        songs: songs.collect(),
        ignored,
    }
}

/// DeadSync finds it too, but keeps it to itself. This is the function that it uses for images. It does not know the `*` that
/// `Pack.ini` can have in a name: then the image is found by its own name or size.
fn background(pack: &Path) -> Option<PathBuf> {
    let ini = pack_ini(pack);
    let name = value_of(text_that_counts(&ini), "Background").unwrap_or_default();
    resolve_song_assets(pack, "", name).1
}

/// Empty if there is none.
fn pack_ini(pack: &Path) -> Vec<u8> {
    let is_ini = |file: &PathBuf| file_name(file).eq_ignore_ascii_case("Pack.ini");
    let ini = files_in(pack).find(is_ini);
    ini.and_then(|file| fs::read(file).ok()).unwrap_or_default()
}

fn sync(sync: SyncPref) -> Sync {
    match sync {
        SyncPref::Default => Sync::SYNC_UNKNOWN,
        SyncPref::Null => Sync::NULL_SYNC,
        SyncPref::Itg => Sync::ITG_SYNC,
    }
}

fn not_empty(text: String) -> Option<String> {
    (!text.trim().is_empty()).then_some(text)
}

impl SongFolder {
    /// The name of the folder, as playlists have it.
    #[must_use]
    pub fn name(&self) -> String {
        file_name(&self.folder)
    }
}

/// The last part of a path, as text.
fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
