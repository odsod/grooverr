//! Files and judged packs in tests.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Value as Json, json};

use super::{TestServer, site::serve, song_folder};

/// The content of all files in a folder, by their paths in it. A folder has none.
pub type Tree = BTreeMap<PathBuf, Option<Vec<u8>>>;

pub fn tree(folder: &Path) -> Tree {
    let mut found = Tree::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(next) = folders.pop() {
        for entry in fs::read_dir(next).into_iter().flatten() {
            let path = entry.unwrap().path();
            let content = path.is_file().then(|| fs::read(&path).unwrap());
            if path.is_dir() {
                folders.push(path.clone());
            }
            found.insert(path.strip_prefix(folder).unwrap().to_owned(), content);
        }
    }
    found
}

/// The folders of the songs, such as `Pack/Song`.
pub fn songs_in(folder: &Path) -> Vec<String> {
    let files = tree(folder).into_keys();
    let simfiles = files.filter(|file| file.ends_with("song.sm"));
    simfiles
        .map(|file| file.parent().unwrap().to_str().unwrap().to_owned())
        .collect()
}

pub fn files_under(root: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries {
            let entry = entry.unwrap();
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("._") {
                continue;
            }
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let relative = path
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned();
                files.insert(relative, fs::read(&path).unwrap());
            }
        }
    }
    files
}

pub fn upload_sources(server: &TestServer) -> Vec<PathBuf> {
    match fs::read_dir(server.packs().join("._grooverr/uploads")) {
        Ok(entries) => entries.map(|entry| entry.unwrap().path()).collect(),
        Err(_) => Vec::new(),
    }
}

pub fn visible_in_folder(server: &TestServer) -> usize {
    fs::read_dir(server.packs())
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| !entry.file_name().to_string_lossy().starts_with("._"))
        .count()
}

/// The number of songs in each pack that DeadSync can read.
pub fn judged_packs(packs: &Path) -> Vec<usize> {
    let cache = tempfile::tempdir().unwrap();
    deadsync_judge::load(packs, cache.path())
        .unwrap()
        .into_iter()
        .map(|pack| pack.songs.len())
        .collect()
}

pub async fn get_download(server: &TestServer, path: &str) -> Json {
    server
        .admin()
        .call("GetDownload", json!({"path": path}))
        .await
        .unwrap()
}

pub async fn wait_state(server: &TestServer, path: &str, state: &str) -> Json {
    server
        .until(async || get_download(server, path).await["state"] == state)
        .await;
    get_download(server, path).await
}

pub async fn create_link(server: &TestServer, url: &str) -> Json {
    server
        .editor()
        .call(
            "CreateDownload",
            json!({"download": {"url": url, "song_folder": song_folder()}}),
        )
        .await
        .unwrap()
}

pub async fn upload_good(server: &TestServer, name: &str, zip: Vec<u8>) -> Json {
    let made = server.editor().upload(name, zip, None).await.unwrap();
    let path = made["path"].as_str().unwrap().to_owned();
    wait_state(server, &path, "SUCCEEDED").await
}

pub async fn stopped_link(server: &TestServer, zip: Vec<u8>, changes: usize) -> String {
    let url = serve(zip).await;
    let files = server.running.app.files.lock().await;
    let made = create_link(server, &url).await;
    let path = made["path"].as_str().unwrap().to_owned();
    server.running.app.files.stop_after(changes);
    drop(files);
    path
}

pub async fn create_release(server: &TestServer, release: &str) -> Json {
    server
        .editor()
        .call(
            "CreateDownload",
            json!({"download": {"release": release, "song_folder": song_folder()}}),
        )
        .await
        .unwrap()
}

pub async fn download_release(server: &TestServer, release: &str) -> Json {
    let made = create_release(server, release).await;
    let path = made["path"].as_str().unwrap().to_owned();
    wait_state(server, &path, "SUCCEEDED").await
}

pub async fn release_preview(server: &TestServer, release: &str) -> Json {
    server
        .member()
        .call(
            "GetReleasePreview",
            json!({"path": format!("{release}/preview")}),
        )
        .await
        .unwrap()
}
