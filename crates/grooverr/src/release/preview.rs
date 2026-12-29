//! The archives of single songs, and the previews made from them.

use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

use grooverr_deadsync::song::SongReader;
use grooverr_proto::v1::{Release, ReleasePreview, problem::Reason};
use tokio::{io::AsyncWriteExt, sync::Mutex};
use tokio_util::sync::CancellationToken;

use super::{FetchError, fetch, parts};
use crate::{
    app::App,
    indexer,
    server::{
        error::{self, Error, blocked_by_problem, storage_failed},
        files::relative_in,
        media::{self, MediaFile},
        problems, unpack,
        work::blocking,
    },
    song,
};

/// The largest previews in all, together.
const PREVIEW_BYTES: u64 = 512 * 1024 * 1024;
const MUSIC_FILE: &str = "music";

/// The lock of the preview cache, so two calls fetch one song once.
#[derive(Debug, Clone, Default)]
pub struct PreviewCache {
    lock: Arc<Mutex<()>>,
}

/// Gets the preview of one release.
///
/// # Errors
///
/// `NOT_FOUND` if it is not there, `INVALID_FIELD` for a pack, or a site failure as a problem.
pub(crate) async fn get(app: &App, path: String) -> Result<ReleasePreview, Error> {
    let Some(release_path) = path.strip_suffix("/preview") else {
        return Err(error::not_found(&path));
    };
    let release_path = release_path.to_owned();
    let (_, _, release_id) = parts(&release_path).ok_or_else(|| error::not_found(&path))?;
    if !release_id.starts_with("song-") {
        return Err(error::invalid_field("path", "A pack has no preview."));
    }
    let release = fetch(app, &release_path)
        .await
        .map_err(|failure| fetch_error(&release_path, failure))?;
    let sync = if let Some(sync) = release.published_sync.and_then(|sync| sync.as_known()) {
        Some(sync)
    } else if let Some(pack) = release.pack_release.as_deref() {
        match fetch(app, pack).await {
            Ok(pack) => pack.published_sync.and_then(|sync| sync.as_known()),
            Err(FetchError::NotFound) => None,
            Err(failure) => return Err(fetch_error(pack, failure)),
        }
    } else {
        None
    };
    let delta = song::preview::delta(sync);
    let folder = preview_folder(app, &release_path)?;
    if !folder.join("archive.zip").is_file() {
        let _guard = app.previews.lock.lock().await;
        if !folder.join("archive.zip").is_file() {
            return prepare(app, &folder, &release, delta).await;
        }
    }
    let (preview, _) = load(&folder, delta, &release_path).await?;
    Ok(preview)
}

async fn prepare(
    app: &App,
    folder: &Path,
    release: &Release,
    delta: f32,
) -> Result<ReleasePreview, Error> {
    let root = folder.parent().expect("a preview folder is under previews");
    let temp = root.join(format!(
        ".tmp-{}",
        folder.file_name().unwrap_or_default().to_string_lossy()
    ));
    let release_path = release.path.as_deref().expect("a release has a path");
    let temp_make = temp.clone();
    let root_clean = root.to_owned();
    blocking(move || {
        clean_leftovers(&root_clean);
        let _ = fs::remove_dir_all(&temp_make);
        fs::create_dir_all(&temp_make).map_err(|error| storage_failed(&temp_make, &error))
    })
    .await?;
    let download = super::download(app, release_path, release)
        .await
        .map_err(|failure| fetch_error(release_path, failure))?;
    let archive_temp = temp.join("archive.zip");
    save_archive(download, archive_temp.clone()).await?;

    let tree = temp.join("song");
    let archive_inspect = archive_temp.clone();
    let pack_name = release.pack_display_name.clone();
    let files = app.files.unshared();
    let stop = CancellationToken::new();
    blocking(move || {
        let plan = unpack::inspect(&archive_inspect, pack_name.as_deref())
            .map_err(|failure| blocked_by_problem(failure.problem()))?;
        if plan.songs.len() != 1 {
            return Err(refused(
                "The archive of the song does not have exactly one song folder.",
            ));
        }
        let _ = unpack::extract(&files, &archive_inspect, &plan, &tree, &stop)
            .map_err(|failure| blocked_by_problem(failure.problem()))?;
        Ok(())
    })
    .await?;

    let (preview, music) = load(&temp, delta, release_path).await?;
    let temp_rename = temp.clone();
    let folder_rename = folder.to_owned();
    let root_evict = root.to_owned();
    blocking(move || {
        if let Some(relative) = music {
            let marker = temp_rename.join(MUSIC_FILE);
            fs::write(&marker, relative).map_err(|error| storage_failed(&marker, &error))?;
        }
        fs::rename(&temp_rename, &folder_rename)
            .map_err(|error| storage_failed(&folder_rename, &error))?;
        evict(&root_evict, PREVIEW_BYTES, &folder_rename)
            .map_err(|error| storage_failed(&root_evict, &error))
    })
    .await?;
    Ok(preview)
}

/// The archive of a release in the cache, if it is there or a preview of it is on its way.
pub(crate) async fn cached_archive(app: &App, release_path: &str) -> Option<PathBuf> {
    let folder = preview_folder(app, release_path).ok()?;
    let archive = folder.join("archive.zip");
    if archive.is_file() {
        let _ = touch(&folder);
        return Some(archive);
    }
    let _guard = app.previews.lock.lock().await;
    archive.is_file().then(|| {
        let _ = touch(&folder);
        archive
    })
}

/// The file for `/media/{release}/audio`. It reads no simfile and asks no site.
///
/// # Errors
///
/// If the files cannot be read.
pub(crate) async fn media_file(
    app: &App,
    resource: &str,
    kind: &str,
) -> Result<Option<MediaFile>, Error> {
    if kind != "audio" {
        return Ok(None);
    }
    let Ok(folder) = preview_folder(app, resource) else {
        return Ok(None);
    };
    let folder_check = folder.clone();
    blocking(move || {
        let audio = || -> Option<MediaFile> {
            if !folder_check.join("archive.zip").is_file() {
                return None;
            }
            let relative = fs::read_to_string(folder_check.join(MUSIC_FILE))
                .ok()?
                .trim()
                .to_owned();
            let file = folder_check.join(&relative);
            let inside = relative_in(&folder_check, &file).is_some_and(|path| !path.is_empty());
            if !inside || !file.is_file() {
                return None;
            }
            let _ = touch(&folder_check);
            Some(MediaFile {
                root: folder_check.clone(),
                file: relative,
            })
        };
        Ok(audio())
    })
    .await
}

fn refused(message: impl Into<String>) -> Error {
    blocked_by_problem(problems::new(Reason::ARCHIVE_REFUSED, message))
}

fn fetch_error(path: &str, failure: FetchError) -> Error {
    match failure {
        FetchError::NotFound => error::not_found(path),
        FetchError::Site(problem) => blocked_by_problem(*problem),
        FetchError::Fault(error) => error,
    }
}

fn preview_folder(app: &App, release_path: &str) -> Result<PathBuf, Error> {
    let (info, _, id) = parts(release_path).ok_or_else(|| error::not_found(release_path))?;
    let previews = app.config.config_dir.join("previews");
    Ok(previews.join(format!("{}--{id}", info.id)))
}

fn clean_leftovers(root: &Path) {
    for entry in fs::read_dir(root).into_iter().flatten().flatten() {
        if !entry.file_name().to_string_lossy().starts_with(".tmp-") {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            let _ = fs::remove_dir_all(path);
        } else {
            let _ = fs::remove_file(path);
        }
    }
}

fn touch(folder: &Path) -> io::Result<()> {
    File::open(folder)?.set_modified(SystemTime::now())
}

async fn save_archive(
    mut download: grooverr_indexers::Download,
    path: PathBuf,
) -> Result<(), Error> {
    let mut file = tokio::fs::File::create(&path)
        .await
        .map_err(|error| storage_failed(&path, &error))?;
    let mut bytes = 0_u64;
    while let Some(chunk) = download
        .chunk()
        .await
        .map_err(|failure| blocked_by_problem(indexer::problem(&failure)))?
    {
        bytes += chunk.len() as u64;
        if bytes > PREVIEW_BYTES {
            return Err(refused("The archive of the song is larger than 512 MiB."));
        }
        file.write_all(&chunk)
            .await
            .map_err(|error| storage_failed(&path, &error))?;
    }
    file.sync_all()
        .await
        .map_err(|error| storage_failed(&path, &error))
}

async fn load(
    folder: &Path,
    delta: f32,
    release_path: &str,
) -> Result<(ReleasePreview, Option<String>), Error> {
    let folder_buf = folder.to_owned();
    let (simfile, sample_start_seconds, sample_length_seconds, music) = blocking(move || {
        let song_folder = find_song_folder(&folder_buf)?;
        let simfile = grooverr_deadsync::scan::song_simfile(&song_folder)
            .ok_or_else(|| refused("The archive of the song has no simfile."))?;
        let read = SongReader::default().read(&simfile).map_err(|cause| {
            blocked_by_problem(problems::new(
                Reason::INVALID_FILE,
                format!("{}: {cause}", simfile.display()),
            ))
        })?;
        let music = read
            .media
            .music
            .map(|music| {
                if music.is_absolute() {
                    music
                } else {
                    simfile.parent().unwrap_or(Path::new("")).join(music)
                }
            })
            .filter(|music| music.is_file());
        let relative = music.and_then(|music| relative_in(&folder_buf, &music));
        let _ = touch(&folder_buf);
        Ok((
            simfile,
            read.media.sample_start_seconds,
            read.media.sample_length_seconds,
            relative,
        ))
    })
    .await?;
    let steps = song::preview::read_steps(simfile, delta).await?;
    let preview = ReleasePreview {
        path: Some(format!("{release_path}/preview")),
        audio_url: music.as_ref().map(|_| media::url(release_path, "audio")),
        sample_offset_seconds: sample_start_seconds,
        sample_length_seconds,
        steps,
        ..ReleasePreview::default()
    };
    Ok((preview, music))
}

fn find_song_folder(folder: &Path) -> Result<PathBuf, Error> {
    let root = folder.join("song");
    let folders = fs::read_dir(&root)
        .map_err(|error| storage_failed(&root, &error))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect::<Vec<_>>();
    let Some(one) = folders.first() else {
        return Err(refused("The archive of the song has no song folder."));
    };
    if folders.len() > 1 {
        return Err(refused("The archive of the song has several song folders."));
    }
    Ok(one.clone())
}

/// Removes the oldest previews until they fit, but never `keep`.
pub(crate) fn evict(root: &Path, limit: u64, keep: &Path) -> io::Result<()> {
    let mut entries = Vec::new();
    let mut total = 0_u64;
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() || entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let path = entry.path();
        let size = directory_size(&path)?;
        let modified = entry
            .metadata()?
            .modified()
            .unwrap_or(SystemTime::UNIX_EPOCH);
        total = total.saturating_add(size);
        entries.push((modified, path, size));
    }
    entries.sort_by_key(|(modified, path, _)| (*modified, path.clone()));
    for (_, path, size) in entries {
        if total <= limit {
            break;
        }
        if path != keep && fs::remove_dir_all(&path).is_ok() {
            total = total.saturating_sub(size);
        }
    }
    Ok(())
}

fn directory_size(folder: &Path) -> io::Result<u64> {
    let mut total = 0_u64;
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let metadata = entry.metadata()?;
        let size = if metadata.is_dir() {
            directory_size(&entry.path())?
        } else {
            metadata.len()
        };
        total = total.saturating_add(size);
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn the_oldest_previews_go_but_not_the_new_one() {
        let root = tempfile::tempdir().unwrap();
        for (name, size, seconds) in [("old", 100, 1), ("middle", 100, 2), ("new", 100, 3)] {
            let folder = root.path().join(name);
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("archive.zip"), vec![0_u8; size]).unwrap();
            File::open(&folder)
                .unwrap()
                .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(seconds))
                .unwrap();
        }
        evict(root.path(), 250, &root.path().join("new")).unwrap();
        assert!(!root.path().join("old").exists());
        assert!(root.path().join("middle").exists());
        assert!(root.path().join("new").exists());

        evict(root.path(), 50, &root.path().join("new")).unwrap();
        assert!(!root.path().join("middle").exists());
        assert!(root.path().join("new").exists());
    }
}
