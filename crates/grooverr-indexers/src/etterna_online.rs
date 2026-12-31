//! `Etterna Online`. Its catalog and rankings are JSON; its files are on another host.

use grooverr_proto::v1::{
    Difficulty, Publication, Ranking, RankingEntry, Release, StepsType,
    ranking_entry::Type as EntryType,
    release::{Steps, Type},
};
use serde::Deserialize;

use async_trait::async_trait;

use crate::{
    Failure, Http, Indexer, Info, PackList, Provides, RankingList, SitePack, Want, link, number,
    pack_id_of, parse_json, percent_encode, song_ref,
};

pub(crate) const ID: &str = "etterna-online";
const SITE: &str = "https://etternaonline.com/";

pub(crate) static INFO: Info = Info {
    id: ID,
    display_name: "Etterna Online",
    site_url: SITE,
    base_url: "https://api.etternaonline.com/",
    provides: &[Provides::RELEASES, Provides::RANKINGS],
};

pub(crate) struct EtternaOnline(Http);

pub(crate) fn new(http: Http) -> Box<dyn Indexer> {
    Box::new(EtternaOnline(http))
}

const POPULAR: &str = "popular-packs";
const MAX_BODY_BYTES: usize = 16 * 1024 * 1024;
const MAX_PAGES: u32 = 100;

#[async_trait]
impl Indexer for EtternaOnline {
    fn info(&self) -> &'static Info {
        &INFO
    }

    async fn test(&self) -> Result<(), Failure> {
        let http = &self.0;
        let response = pack_page(http, "/api/packs?limit=1").await?;
        if response.data.is_empty() {
            return Err(Failure::Changed("Etterna Online has no packs.".to_owned()));
        }
        Ok(())
    }

    async fn list(&self, want: Want<'_>) -> Result<PackList, Failure> {
        let http = &self.0;
        let releases: Vec<Release> = (match want {
            Want::Newest => {
                let packs = pack_page(http, "/api/packs?limit=200&sort=-date").await?;
                Ok(packs.data.iter().map(pack_release).collect())
            }
            Want::Search(words) => {
                let path = format!(
                    "/api/packs?filter[search]={}&limit=200",
                    percent_encode(words)
                );
                let packs = pack_page(http, &path).await?;
                Ok(packs.data.iter().map(pack_release).collect())
            }
            Want::Pack(release_id) => {
                let pack_id = pack_id_of(release_id).ok_or(Failure::NotFound)?;
                let songs = fetch_songs(http, pack_id).await?;
                Ok(songs
                    .iter()
                    .map(|song| song_release(song, pack_id))
                    .collect())
            }
            Want::AllPacks => {
                let mut packs = Vec::new();
                for page in 1..=MAX_PAGES {
                    let path = format!("/api/packs?limit=1000&page={page}");
                    let response = pack_page(http, &path).await?;
                    let last = response.meta.last_page.max(page);
                    let empty = response.data.is_empty();
                    packs.extend(response.data);
                    if empty || page >= last {
                        break;
                    }
                }
                return Ok(PackList {
                    releases: packs.iter().map(pack_release).collect(),
                    packs: packs.iter().map(site_pack).collect(),
                    ..PackList::default()
                });
            }
        })?;
        Ok(PackList::from(releases))
    }

    async fn get(&self, release_id: &str) -> Result<Release, Failure> {
        let http = &self.0;
        if let Some(id) = pack_id_of(release_id) {
            return Ok(pack_release(&fetch_pack(http, id).await?));
        }
        let (pack_id, song_id) = song_ref(release_id).ok_or(Failure::NotFound)?;
        let songs = fetch_songs(http, pack_id).await?;
        let song = songs
            .iter()
            .find(|song| song.id == song_id)
            .ok_or(Failure::NotFound)?;
        Ok(song_release(song, pack_id))
    }

    async fn download(&self, release: &Release) -> Result<crate::Download, Failure> {
        let http = &self.0;
        let release_id = crate::release_id(release).ok_or(Failure::NotFound)?;
        if let Some(pack_id) = pack_id_of(release_id) {
            let url = pack_url(http, pack_id).await?;
            return http.download_url(&url).await;
        }
        let (pack_id, _) = song_ref(release_id).ok_or(Failure::NotFound)?;
        let url = pack_url(http, pack_id).await?;
        let title = release.display_name.as_deref().unwrap_or_default();
        let pack_release = format!("pack-{pack_id}");
        http.song_archive(self, &pack_release, &url, title).await
    }

    async fn rankings(&self) -> Result<Vec<RankingList>, Failure> {
        let http = &self.0;
        let response = pack_page(http, "/api/packs?limit=200&sort=-popularity").await?;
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
        Ok(vec![crate::RankingList {
            ranking,
            entries,
            levels: std::collections::HashMap::new(),
            ..crate::RankingList::default()
        }])
    }
}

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

async fn pack_page(http: &Http, path: &str) -> Result<PackPage, Failure> {
    let response = http.get_response(path, true, None).await?;
    let text = crate::read_text(response, MAX_BODY_BYTES).await?;
    parse_json(&text, "Etterna Online")
}

async fn fetch_pack(http: &Http, id: u64) -> Result<Pack, Failure> {
    let path = format!("/api/packs/{id}");
    let response = http.get_response(&path, true, None).await?;
    let text = crate::read_text(response, MAX_BODY_BYTES).await?;
    let one: PackOne = parse_json(&text, "Etterna Online")?;
    Ok(one.data)
}

async fn fetch_songs(http: &Http, pack_id: u64) -> Result<Vec<Song>, Failure> {
    let mut songs = Vec::new();
    for page in 1..=MAX_PAGES {
        let path = format!("/api/packs/{pack_id}/songs?limit=500&page={page}");
        let response = http.get_response(&path, true, None).await?;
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

async fn pack_url(http: &Http, pack_id: u64) -> Result<String, Failure> {
    let pack = fetch_pack(http, pack_id).await?;
    pack.download
        .filter(|url| !url.trim().is_empty())
        .ok_or_else(|| link::unsupported("The pack has no download link."))
}

fn site_pack(pack: &Pack) -> SitePack {
    SitePack {
        id: pack.id.to_string(),
        updated_at: None,
        publication: Publication {
            display_name: Some(pack.name.clone()),
            song_count: pack.song_count.filter(|count| *count >= 0),
            etterna_online_play_count: pack.play_count.filter(|count| *count >= 0).map(number),
            ..Publication::default()
        },
    }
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
        length_seconds: song.length.as_deref().and_then(crate::rounded),
        has_preview: Some(true),
        steps,
        ..Release::default()
    }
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
