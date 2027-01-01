//! A made-up `ArrowCloud` with players, their plays and one pack.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde_json::{Value as Json, json};

use super::site::{Asked, FakeSite, Reply};

pub const INDEXER: &str = "indexers/arrowcloud";

/// A play as the site has it, the normal one unless a test says more.
#[derive(Debug, Clone)]
pub struct CloudPlay {
    pub id: u64,
    pub hash: String,
    /// When the site received it, in milliseconds.
    pub received_at_ms: i64,
    /// Not set for a play without a result.
    pub judgments: Option<[u32; 6]>,
    pub music_rate: f64,
    pub score: &'static str,
}

impl CloudPlay {
    pub fn new(id: u64, hash: &str, received_at_ms: i64) -> Self {
        Self {
            id,
            hash: hash.to_owned(),
            received_at_ms,
            judgments: Some([100, 20, 5, 2, 1, 3]),
            music_rate: 1.0,
            score: "95.50",
        }
    }

    fn json(&self) -> Json {
        let time = jiff::Timestamp::from_millisecond(self.received_at_ms).unwrap();
        let result = |leaderboard: &str,
                      fantastic: Json,
                      [_, excellent, great, decent, way_off, miss]: [u32; 6]| {
            let mut judgments = json!({
                "Excellent": excellent, "Great": great, "Decent": decent, "Way Off": way_off, "Miss": miss,
            });
            judgments
                .as_object_mut()
                .unwrap()
                .extend(fantastic.as_object().unwrap().clone());
            json!({"leaderboard": leaderboard, "data": {
                "score": self.score, "grade": "S+", "judgments": judgments, "musicRate": self.music_rate,
                "radar": {"holdsHeld": 8, "holdsTotal": 10, "rollsHit": 1, "rollsTotal": 2, "minesDodged": 3, "minesTotal": 4},
            }})
        };
        let leaderboards = self.judgments.map_or_else(Vec::new, |counts| {
            let [fantastic, ..] = counts;
            vec![
                result("EX", json!({"Fantastic (15ms)": fantastic / 2, "Fantastic (23ms)": fantastic - fantastic / 2}), counts),
                result("ITG", json!({"Fantastic (23ms)": fantastic}), counts),
            ]
        });
        json!({
            "playId": self.id,
            "chart": {"hash": self.hash, "title": "Song", "artist": "Somebody", "stepsType": "dance-single", "meter": 9},
            "leaderboards": leaderboards,
            "createdAt": time.to_string(),
        })
    }
}

/// What the site has of a player.
#[derive(Debug, Clone, Default)]
pub struct CloudPlayer {
    pub id: &'static str,
    pub alias: &'static str,
    pub plays: Vec<CloudPlay>,
}

#[derive(Debug, Default)]
struct Data {
    players: Vec<CloudPlayer>,
    /// The hashes of the charts of its pack, each of a song of its own.
    pack: Vec<String>,
    page_size: usize,
    /// How many pages of plays it still gives before it is down. Not set is no limit.
    pages_left: Option<usize>,
    down: bool,
}

/// The site, and what it has.
#[derive(Debug, Clone)]
pub struct Cloud {
    pub site: FakeSite,
    data: Arc<Mutex<Data>>,
}

fn lock(data: &Mutex<Data>) -> MutexGuard<'_, Data> {
    data.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Cloud {
    /// Each page has two plays.
    pub async fn start(players: Vec<CloudPlayer>) -> Self {
        let data = Arc::new(Mutex::new(Data {
            players,
            page_size: 2,
            ..Data::default()
        }));
        let handler = {
            let data = Arc::clone(&data);
            move |asked: &Asked| answer(&mut lock(&data), &asked.path)
        };
        Self {
            site: FakeSite::start_asked(handler).await,
            data,
        }
    }

    pub fn add(&self, player: &str, play: CloudPlay) {
        let mut data = lock(&self.data);
        let player = data.players.iter_mut().find(|known| known.id == player);
        player.unwrap().plays.push(play);
    }

    pub fn delete(&self, play: u64) {
        for player in &mut lock(&self.data).players {
            player.plays.retain(|known| known.id != play);
        }
    }

    pub fn remove_player(&self, id: &str) {
        lock(&self.data).players.retain(|player| player.id != id);
    }

    pub fn set_pack(&self, hashes: &[&str]) {
        lock(&self.data).pack = hashes.iter().map(|&hash| hash.to_owned()).collect();
    }

    /// Goes down after this many pages of plays.
    pub fn set_pages_left(&self, pages: Option<usize>) {
        lock(&self.data).pages_left = pages;
    }

    pub fn set_down(&self, down: bool) {
        lock(&self.data).down = down;
    }

    /// The pages of this player that were asked for.
    pub fn pages_of(&self, player: &str) -> usize {
        let path = format!("/user/{player}?");
        self.site
            .paths()
            .iter()
            .filter(|asked| asked.starts_with(&path))
            .count()
    }
}

fn answer(data: &mut Data, path: &str) -> Reply {
    if data.down {
        return Reply::status(500);
    }
    let (place, query) = path.split_once('?').unwrap_or((path, ""));
    let value = |name: &str| {
        let mut pairs = query.split('&').filter_map(|pair| pair.split_once('='));
        pairs
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value.to_owned())
    };
    let page = value("page")
        .and_then(|page| page.parse::<usize>().ok())
        .unwrap_or(1);
    let json = |json: Json| Reply::ok(json.to_string());
    match place {
        "/users" => {
            let words = value("search").unwrap_or_default().to_lowercase();
            let found = data
                .players
                .iter()
                .filter(|player| player.alias.to_lowercase().contains(&words));
            let found = found.map(|player| json!({
                "id": player.id, "alias": player.alias, "country": "Sweden", "lastPlayedAt": null,
                "card": {"headline": {"plays": player.plays.len()}},
            }));
            json(json!({"data": found.collect::<Vec<_>>(), "meta": {}}))
        }
        "/packs" => json(json!({"data": [{
            "id": 301, "name": "Cloud Pack", "simfileCount": data.pack.len(), "popularity": 1.0,
            "updatedAt": "2026-12-29T07:00:00.000Z",
        }], "meta": {"hasNextPage": false}})),
        "/simfiles" => {
            let songs = data.pack.iter().enumerate().map(|(index, hash)| json!({
                "title": format!("Cloud Song {index}"), "artist": "Somebody",
                "charts": [{"hash": hash, "stepsType": "dance-single", "difficulty": "hard", "meter": 9}],
            }));
            json(json!({"data": songs.collect::<Vec<_>>(), "meta": {"hasNextPage": false}}))
        }
        _ => {
            if let Some(left) = &mut data.pages_left {
                if *left == 0 {
                    return Reply::status(500);
                }
                *left -= 1;
            }
            let player = place.strip_prefix("/user/");
            let player = player.and_then(|id| data.players.iter().find(|player| player.id == id));
            let Some(player) = player else {
                return Reply::status(404);
            };
            let mut plays = player.plays.clone();
            plays.sort_by_key(|play| std::cmp::Reverse((play.received_at_ms, play.id)));
            let first = (page - 1) * data.page_size;
            let shown = plays
                .iter()
                .skip(first)
                .take(data.page_size)
                .map(CloudPlay::json);
            json(json!({
                "user": {"id": player.id, "alias": player.alias, "country": {"code": "SE"},
                    "recentPlays": shown.collect::<Vec<_>>()},
                "recentPlaysMeta": {"total": plays.len(), "hasNextPage": first + data.page_size < plays.len()},
            }))
        }
    }
}
