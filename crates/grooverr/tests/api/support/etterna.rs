//! A fake `Etterna Online` API and file host.

use std::sync::{Arc, Mutex, PoisonError};

use serde_json::{Value as Json, json};

use super::site::{FakeSite, Reply};

#[derive(Clone)]
pub struct EtternaPack {
    pub id: u64,
    pub name: String,
    pub file_name: String,
    pub song_count: i32,
    pub play_count: i64,
    pub size: String,
    pub songs: Vec<Json>,
}

pub async fn etterna_site(packs: Vec<EtternaPack>, archive: Vec<u8>) -> FakeSite {
    let base = Arc::new(Mutex::new(String::new()));
    let base_for = Arc::clone(&base);
    let site = FakeSite::start(move |path| {
        let base = base_for
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if base.is_empty() {
            return Reply::status(500);
        }
        if path.starts_with("/ranked/") {
            return Reply::ok(archive.clone()).header("Content-Type", "application/zip");
        }
        if let Some(rest) = path.strip_prefix("/api/packs/") {
            if let Some((id, _)) = rest.split_once("/songs") {
                let Some(pack) = packs.iter().find(|pack| pack.id.to_string() == id) else {
                    return Reply::status(404);
                };
                let page = query(path, "page")
                    .and_then(|value| value.parse::<usize>().ok())
                    .unwrap_or(1);
                let start = (page - 1) * 500;
                let data = pack
                    .songs
                    .iter()
                    .skip(start)
                    .take(500)
                    .cloned()
                    .collect::<Vec<_>>();
                let last = pack.songs.len().div_ceil(500).max(1);
                return Reply::ok(
                    json!({"data": data, "meta": {"current_page": page, "last_page": last}})
                        .to_string(),
                );
            }
            let Ok(id) = rest.parse::<u64>() else {
                return Reply::status(404);
            };
            return match packs.iter().find(|pack| pack.id == id) {
                Some(pack) => Reply::ok(json!({"data": pack_json(pack, &base)}).to_string()),
                None => Reply::status(404),
            };
        }
        if path.starts_with("/api/packs") {
            let mut selected = packs.clone();
            if query(path, "sort").as_deref() == Some("-popularity") {
                selected.sort_by_key(|a| std::cmp::Reverse(a.play_count));
            } else if let Some(words) = query(path, "filter[search]") {
                let needle = words.to_lowercase();
                selected.retain(|pack| pack.name.to_lowercase().contains(&needle));
            }
            let limit = query(path, "limit")
                .and_then(|value| value.parse::<usize>().ok())
                .unwrap_or(200);
            let page = query(path, "page")
                .and_then(|value| value.parse::<usize>().ok())
                .unwrap_or(1);
            let start = (page - 1) * limit;
            let data = selected
                .iter()
                .skip(start)
                .take(limit)
                .map(|pack| pack_json(pack, &base))
                .collect::<Vec<_>>();
            let last = selected.len().div_ceil(limit).max(1);
            return Reply::ok(
                json!({"data": data, "meta": {"current_page": page, "last_page": last}})
                    .to_string(),
            );
        }
        Reply::status(404)
    })
    .await;
    base.lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone_from(&site.url);
    site
}

fn pack_json(pack: &EtternaPack, base: &str) -> Json {
    json!({
        "id": pack.id,
        "name": pack.name,
        "play_count": pack.play_count,
        "song_count": pack.song_count,
        "size": pack.size,
        "download": format!("{base}/ranked/{}", pack.file_name),
        "tags": [],
    })
}

fn query(path: &str, key: &str) -> Option<String> {
    let query = path.split_once('?')?.1;
    for pair in query.split('&') {
        let (name, value) = pair.split_once('=').unwrap_or((pair, ""));
        if name == key {
            return Some(decode(value));
        }
    }
    None
}

fn decode(value: &str) -> String {
    value
        .replace("%5B", "[")
        .replace("%5D", "]")
        .replace("%20", " ")
}
