//! Finds the packs and songs in libraries, as DeadSync does. It reads `Pack.ini`, and no simfile.

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

use deadsync_chart::SyncPref;
use deadsync_simfile::scan::{PackScan, SongScan, merge_pack_scans, scan_song_roots};
use grooverr_proto::v1::{Pack, Sync};
use rssp::assets::resolve_song_assets;

use crate::correct::{text_that_counts, value_of};

/// What is in the libraries.
#[derive(Debug, Default)]
pub struct Scan {
    /// The packs. One that is in several libraries is there once, with the songs of all.
    pub packs: Vec<PackFolder>,
    /// The folders that DeadSync does not take.
    pub refused: Vec<Refused>,
    /// How much each library has, in the order of the libraries.
    pub counts: Vec<Count>,
}

/// How much is in one library, also if another one has the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Count {
    /// The packs.
    pub packs: usize,
    /// The songs.
    pub songs: usize,
}

/// A pack on disk.
#[derive(Debug)]
pub struct PackFolder {
    /// What `Pack.ini` and the folders say. All else is not set.
    pub pack: Pack,
    /// The folder. If the pack is in several libraries, that of the last one.
    pub folder: PathBuf,
    /// The banner, if there is one.
    pub banner: Option<PathBuf>,
    /// The background, if there is one.
    pub background: Option<PathBuf>,
    /// The songs.
    pub songs: Vec<SongFolder>,
    /// The folders of this pack with songs that are too deep, which DeadSync leaves out. One for each library.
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

/// Looks through all libraries. If two have the same song, that of the later one counts.
///
/// The libraries must be there: one that is missing looks as if it had no songs.
#[must_use]
pub fn scan(libraries: &[PathBuf]) -> Scan {
    let mut all_packs = Vec::new();
    let mut ignored = Vec::new();
    let mut scan = Scan::default();
    for library in libraries {
        let (mut packs, failures) = scan_song_roots(std::slice::from_ref(library));
        for pack in &mut packs {
            add_unreadable_songs(pack);
        }
        scan.counts.push(Count {
            packs: packs.len(),
            songs: packs.iter().map(|pack| pack.songs.len()).sum(),
        });
        let failures = failures.into_iter().map(|failure| Refused {
            folder: failure.path,
            reason: failure.error,
        });
        // DeadSync says it in the same way if it takes a pack without some of its songs, and if it does not take it.
        let (some, all): (Vec<_>, Vec<_>) =
            failures.partition(|refused| packs.iter().any(|pack| pack.dir == refused.folder));
        ignored.extend(some);
        scan.refused.extend(all);
        all_packs.extend(packs);
    }
    scan.packs = merge_pack_scans(all_packs)
        .into_iter()
        .map(|pack| pack_folder(pack, &mut ignored))
        .collect();
    scan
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
    let folders = files_in(&pack.dir).filter(|folder| folder.is_dir() && !known.contains(folder));
    for dir in folders {
        let simfile = files_in(&dir).find(|file| {
            file.extension().is_some_and(|extension| {
                extension.eq_ignore_ascii_case("dwi") || extension.eq_ignore_ascii_case("sma")
            })
        });
        pack.songs
            .extend(simfile.map(|simfile| SongScan { dir, simfile }));
    }
}

fn files_in(folder: &Path) -> impl Iterator<Item = PathBuf> {
    let entries = fs::read_dir(folder).into_iter().flatten();
    entries.filter_map(|entry| Some(entry.ok()?.path()))
}

fn pack_folder(scan: PackScan, ignored: &mut Vec<Refused>) -> PackFolder {
    let folder_name = scan.group_name;
    // The same pack in another library has the same name.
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
        published_sync: published_sync(scan.sync_pref).map(Into::into),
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
    let is_ini = |file: &PathBuf| file_name(file).eq_ignore_ascii_case("Pack.ini");
    let ini = files_in(pack).find(is_ini);
    let ini = ini.and_then(|file| fs::read(file).ok()).unwrap_or_default();
    let name = value_of(text_that_counts(&ini), "Background").unwrap_or_default();
    resolve_song_assets(pack, "", name).1
}

fn published_sync(sync: SyncPref) -> Option<Sync> {
    match sync {
        SyncPref::Default => None,
        SyncPref::Null => Some(Sync::NULL_SYNC),
        SyncPref::Itg => Some(Sync::ITG_SYNC),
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
