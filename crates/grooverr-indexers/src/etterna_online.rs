//! `Etterna Online`. Its catalog and rankings are JSON; its files are on another host.

use grooverr_proto::v1::{
    Difficulty, Ranking, RankingEntry, Release, StepsType,
    ranking_entry::Type as EntryType,
    release::{Steps, Type},
};
use serde::Deserialize;

use crate::{Client, Failure, Want, link, number, pack_id_of, parse_json, percent_encode};

pub(crate) const ID: &str = "etterna-online";
const SITE: &str = "https://etternaonline.com/";
const POPULAR: &str = "popular-packs";
const MAX_BODY_BYTES: usize = 16 * 1024 * 1024;
const MAX_PAGES: u32 = 100;

#[derive(Deserialize)]
struct PackPage {
    data: Vec<Pack>,
    #[serde(default)]
    meta: Meta,
}

#[derive(Deserialize)]
struct PackOne {
    data: Pack,
}

#[derive(Deserialize, Default)]
struct Meta {
    #[serde(default)]
    last_page: u32,
}

#[derive(Deserialize)]
struct Pack {
    id: u64,
    name: String,
    #[serde(default)]
    play_count: Option<i64>,
    #[serde(default)]
    song_count: Option<i32>,
    #[serde(default)]
    download: Option<String>,
    #[serde(default)]
    size: Option<String>,
}

#[derive(Deserialize)]
struct SongPage {
    data: Vec<Song>,
    #[serde(default)]
    meta: Meta,
}

#[derive(Deserialize)]
struct Song {
    id: u64,
    name: String,
    #[serde(default)]
    artist: Option<String>,
    #[serde(default)]
    author: Option<String>,
    #[serde(default)]
    min_bpm: Option<String>,
    #[serde(default)]
    max_bpm: Option<String>,
    #[serde(default)]
    length: Option<String>,
    #[serde(default)]
    difficulties: Vec<SongDifficulty>,
    #[serde(default)]
    packs: Vec<PackRef>,
}

#[derive(Deserialize)]
struct SongDifficulty {
    #[serde(default)]
    name: String,
    #[serde(default)]
    keys: Option<i32>,
}

#[derive(Deserialize)]
struct PackRef {
    id: u64,
    #[serde(default)]
    name: String,
}

pub(crate) async fn list(
    client: &Client,
    base: &str,
    want: Want<'_>,
    cookie: Option<&str>,
) -> Result<Vec<Release>, Failure> {
    match want {
        Want::Newest => {
            let packs = pack_page(client, base, "/api/packs?limit=200&sort=-date", cookie).await?;
            Ok(packs.data.iter().map(pack_release).collect())
        }
        Want::Search(words) => {
            let path = format!(
                "/api/packs?filter[search]={}&limit=200",
                percent_encode(words)
            );
            let packs = pack_page(client, base, &path, cookie).await?;
            Ok(packs.data.iter().map(pack_release).collect())
        }
        Want::Pack(release_id) => {
            let pack_id = pack_id_of(release_id).ok_or(Failure::NotFound)?;
            let songs = fetch_songs(client, base, pack_id, cookie).await?;
            Ok(songs
                .iter()
                .map(|song| song_release(song, pack_id))
                .collect())
        }
        Want::AllPacks => {
            let mut packs = Vec::new();
            for page in 1..=MAX_PAGES {
                let path = format!("/api/packs?limit=1000&page={page}");
                let response = pack_page(client, base, &path, cookie).await?;
                let last = response.meta.last_page.max(page);
                let empty = response.data.is_empty();
                packs.extend(response.data);
                if empty || page >= last {
                    break;
                }
            }
            Ok(packs.iter().map(pack_release).collect())
        }
    }
}

pub(crate) async fn get(
    client: &Client,
    base: &str,
    release_id: &str,
    cookie: Option<&str>,
) -> Result<Release, Failure> {
    if let Some(id) = pack_id_of(release_id) {
        return Ok(pack_release(&fetch_pack(client, base, id, cookie).await?));
    }
    let (pack_id, song_id) = song_ref(release_id).ok_or(Failure::NotFound)?;
    let songs = fetch_songs(client, base, pack_id, cookie).await?;
    let song = songs
        .iter()
        .find(|song| song.id == song_id)
        .ok_or(Failure::NotFound)?;
    Ok(song_release(song, pack_id))
}

pub(crate) async fn test(client: &Client, base: &str, cookie: Option<&str>) -> Result<(), Failure> {
    let response = pack_page(client, base, "/api/packs?limit=1", cookie).await?;
    if response.data.is_empty() {
        return Err(Failure::Changed("Etterna Online has no packs.".to_owned()));
    }
    Ok(())
}

pub(crate) async fn download(
    client: &Client,
    base: &str,
    release: &Release,
    cookie: Option<&str>,
) -> Result<crate::Download, Failure> {
    let release_id = crate::release_id(release).ok_or(Failure::NotFound)?;
    if let Some(pack_id) = pack_id_of(release_id) {
        let url = pack_url(client, base, pack_id, cookie).await?;
        return client.download_url(&url).await;
    }
    let (pack_id, _) = song_ref(release_id).ok_or(Failure::NotFound)?;
    let url = pack_url(client, base, pack_id, cookie).await?;
    let title = release.display_name.as_deref().unwrap_or_default();
    let pack_release = format!("pack-{pack_id}");
    let file =
        crate::pack_archive::song_archive(client, ID, &pack_release, &url, title, cookie).await?;
    crate::Download::file(file)
}

pub(crate) async fn rankings(
    client: &Client,
    base: &str,
    cookie: Option<&str>,
) -> Result<Vec<crate::RankingList>, Failure> {
    let response = pack_page(
        client,
        base,
        "/api/packs?limit=200&sort=-popularity",
        cookie,
    )
    .await?;
    if response.data.is_empty() {
        return Err(Failure::Changed(
            "Etterna Online has no packs in its ranking.".to_owned(),
        ));
    }
    let entries = response
        .data
        .iter()
        .enumerate()
        .map(|(index, pack)| RankingEntry {
            path: Some(format!(
                "indexers/{ID}/rankings/{POPULAR}/entries/{}",
                pack.id
            )),
            display_name: Some(pack.name.clone()),
            r#type: Some(EntryType::PACK.into()),
            position: Some(number(index + 1)),
            play_count: pack.play_count.filter(|count| *count >= 0).map(number),
            song_count: pack.song_count.filter(|count| *count >= 0),
            ..RankingEntry::default()
        })
        .collect::<Vec<_>>();
    let ranking = Ranking {
        path: Some(format!("indexers/{ID}/rankings/{POPULAR}")),
        display_name: Some("Popular packs".to_owned()),
        description: Some(
            "Packs in the order of popularity on Etterna Online. The play count is the number of plays of the pack."
                .to_owned(),
        ),
        entry_type: Some(EntryType::PACK.into()),
        entry_count: Some(number(entries.len())),
        page_url: Some(SITE.to_owned()),
        ..Ranking::default()
    };
    Ok(vec![crate::RankingList { ranking, entries }])
}

async fn pack_page(
    client: &Client,
    base: &str,
    path: &str,
    cookie: Option<&str>,
) -> Result<PackPage, Failure> {
    let response = client.get_response(base, path, cookie, true, None).await?;
    let text = crate::read_text(response, MAX_BODY_BYTES).await?;
    parse_json(&text, "Etterna Online")
}

async fn fetch_pack(
    client: &Client,
    base: &str,
    id: u64,
    cookie: Option<&str>,
) -> Result<Pack, Failure> {
    let path = format!("/api/packs/{id}");
    let response = client.get_response(base, &path, cookie, true, None).await?;
    let text = crate::read_text(response, MAX_BODY_BYTES).await?;
    let one: PackOne = parse_json(&text, "Etterna Online")?;
    Ok(one.data)
}

async fn fetch_songs(
    client: &Client,
    base: &str,
    pack_id: u64,
    cookie: Option<&str>,
) -> Result<Vec<Song>, Failure> {
    let mut songs = Vec::new();
    for page in 1..=MAX_PAGES {
        let path = format!("/api/packs/{pack_id}/songs?limit=500&page={page}");
        let response = client.get_response(base, &path, cookie, true, None).await?;
        let text = crate::read_text(response, MAX_BODY_BYTES).await?;
        let response: SongPage = parse_json(&text, "Etterna Online")?;
        let last = response.meta.last_page.max(page);
        let empty = response.data.is_empty();
        songs.extend(response.data);
        if empty || page >= last {
            return Ok(songs);
        }
    }
    Err(Failure::Changed(
        "Etterna Online has too many pages of songs.".to_owned(),
    ))
}

async fn pack_url(
    client: &Client,
    base: &str,
    pack_id: u64,
    cookie: Option<&str>,
) -> Result<String, Failure> {
    let pack = fetch_pack(client, base, pack_id, cookie).await?;
    pack.download
        .filter(|url| !url.trim().is_empty())
        .ok_or_else(|| link::unsupported("The pack has no download link."))
}

fn pack_release(pack: &Pack) -> Release {
    Release {
        path: Some(format!("indexers/{ID}/releases/pack-{}", pack.id)),
        display_name: Some(pack.name.clone()),
        r#type: Some(Type::PACK.into()),
        size_bytes: pack.size.as_deref().and_then(size_bytes),
        page_url: Some(format!("{SITE}packs/{}", pack.id)),
        song_count: pack.song_count,
        ..Release::default()
    }
}

fn song_release(song: &Song, pack_id: u64) -> Release {
    let pack_name = song
        .packs
        .iter()
        .find(|pack| pack.id == pack_id)
        .map(|pack| pack.name.clone())
        .filter(|name| !name.is_empty());
    let mut steps = Vec::new();
    let mut has_steps = false;
    for difficulty in &song.difficulties {
        if difficulty.keys != Some(4) {
            continue;
        }
        let Some(kind) = difficulty_of(&difficulty.name) else {
            continue;
        };
        has_steps = true;
        steps.push(Steps {
            steps_type: Some(StepsType::DANCE_SINGLE.into()),
            difficulty: Some(kind.into()),
            ..Steps::default()
        });
    }
    let steps_types = if has_steps {
        vec![StepsType::DANCE_SINGLE.into()]
    } else {
        Vec::new()
    };
    Release {
        path: Some(format!("indexers/{ID}/releases/song-{pack_id}-{}", song.id)),
        display_name: Some(song.name.clone()),
        r#type: Some(Type::SONG.into()),
        steps_types,
        pack_release: Some(format!("indexers/{ID}/releases/pack-{pack_id}")),
        pack_display_name: pack_name,
        artist: non_empty(song.artist.as_deref()),
        credit: non_empty(song.author.as_deref()),
        min_bpm: song.min_bpm.as_deref().and_then(bpm),
        max_bpm: song.max_bpm.as_deref().and_then(bpm),
        length_seconds: song.length.as_deref().and_then(length_seconds),
        has_preview: Some(true),
        steps,
        ..Release::default()
    }
}

fn song_ref(release_id: &str) -> Option<(u64, u64)> {
    let rest = release_id.strip_prefix("song-")?;
    let (pack_id, song_id) = rest.split_once('-')?;
    Some((pack_id.parse().ok()?, song_id.parse().ok()?))
}

fn difficulty_of(value: &str) -> Option<Difficulty> {
    match value.to_ascii_lowercase().as_str() {
        "beginner" | "novice" => Some(Difficulty::BEGINNER),
        "basic" | "easy" => Some(Difficulty::EASY),
        "difficult" | "medium" => Some(Difficulty::MEDIUM),
        "expert" | "hard" => Some(Difficulty::HARD),
        "challenge" => Some(Difficulty::CHALLENGE),
        "edit" => Some(Difficulty::EDIT),
        _ => None,
    }
}

fn non_empty(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(ToOwned::to_owned)
}

fn bpm(text: &str) -> Option<f64> {
    let value = text.trim().parse::<f64>().ok()?;
    (value.is_finite() && value >= 0.0).then_some(value)
}

fn length_seconds(text: &str) -> Option<i32> {
    let value = text.trim().parse::<f64>().ok()?;
    if !value.is_finite() || value < 0.0 {
        return None;
    }
    value.round().to_string().parse::<i32>().ok()
}

fn size_bytes(text: &str) -> Option<i64> {
    let (value, unit) = text.trim().split_once(' ')?;
    let value = value.replace(',', "").parse::<f64>().ok()?;
    if !value.is_finite() || value < 0.0 {
        return None;
    }
    let factor = match unit.to_ascii_uppercase().as_str() {
        "B" => 1.0,
        "KB" => 1024.0,
        "MB" => 1024.0 * 1024.0,
        "GB" => 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };
    (value * factor).round().to_string().parse::<i64>().ok()
}
