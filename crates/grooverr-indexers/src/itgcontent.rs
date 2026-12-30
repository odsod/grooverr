//! `itgcontent.net`. Its step artists and random packs of songs.

use buffa_types::google::protobuf::Timestamp;
use grooverr_core::id;
use grooverr_proto::v1::{Ranking, RankingEntry, ranking_entry::Type};
use serde::Deserialize;

use crate::{
    Client, Failure, RankingList, number, parse_json, parse_timestamp, timestamp_from_millis,
};

pub(crate) const ID: &str = "itgcontent";
const SITE: &str = "https://itgcontent.net/";
const MAX_BODY_BYTES: usize = 4 * 1024 * 1024;
const STEP_ARTISTS: &str = "step-artists";

#[derive(Deserialize)]
struct Authors {
    built: String,
    authors: Vec<Author>,
}

#[derive(Deserialize)]
struct Author {
    name: String,
    score: f64,
}

#[derive(Deserialize)]
struct Rips {
    rips: Vec<Rip>,
}

#[derive(Deserialize)]
struct Rip {
    id: String,
    at: i64,
    eras: Vec<String>,
    lo: i32,
    hi: i32,
    authors: Vec<String>,
    songs: Vec<RipSong>,
}

#[derive(Deserialize)]
struct RipSong {
    title: String,
    artist: String,
    pack: String,
}

pub(crate) async fn test(client: &Client, base: &str, cookie: Option<&str>) -> Result<(), Failure> {
    let text = client
        .get_text(base, "/booster/authors.json", cookie, MAX_BODY_BYTES)
        .await?;
    let _: Authors = parse_json(&text, "itgcontent.net")?;
    Ok(())
}

pub(crate) async fn rankings(
    client: &Client,
    base: &str,
    cookie: Option<&str>,
) -> Result<Vec<RankingList>, Failure> {
    let text = client
        .get_text(base, "/booster/authors.json", cookie, MAX_BODY_BYTES)
        .await?;
    let authors: Authors = parse_json(&text, "itgcontent.net")?;
    let text = client
        .get_text(base, "/api/rips", cookie, MAX_BODY_BYTES)
        .await?;
    let rips: Rips = parse_json(&text, "itgcontent.net")?;
    let built = parse_timestamp(&format!("{}T00:00:00Z", authors.built));
    let mut lists = vec![step_artists(&authors, built)];
    lists.extend(rips.rips.iter().map(rip_list));
    Ok(lists)
}

fn step_artists(authors: &Authors, update_time: Option<Timestamp>) -> RankingList {
    let entries = authors
        .authors
        .iter()
        .enumerate()
        .map(|(index, author)| RankingEntry {
            path: Some(format!(
                "indexers/{ID}/rankings/{STEP_ARTISTS}/entries/{}",
                id::from_name(&author.name)
            )),
            display_name: Some(author.name.clone()),
            r#type: Some(Type::STEP_ARTIST.into()),
            position: Some(number(index + 1)),
            score: Some(author.score),
            ..RankingEntry::default()
        })
        .collect::<Vec<_>>();
    let ranking = Ranking {
        path: Some(format!("indexers/{ID}/rankings/{STEP_ARTISTS}")),
        update_time: update_time.into(),
        display_name: Some("Step artists".to_owned()),
        description: Some(
            "Step artists in the order of itgcontent.net. The score is the site's score for the step artist."
                .to_owned(),
        ),
        entry_type: Some(Type::STEP_ARTIST.into()),
        entry_count: Some(number(entries.len())),
        page_url: Some(SITE.to_owned()),
        ..Ranking::default()
    };
    RankingList {
        ranking,
        entries,
        levels: std::collections::HashMap::new(),
        releases: std::collections::HashMap::new(),
        ..RankingList::default()
    }
}

fn rip_list(rip: &Rip) -> RankingList {
    let entries = rip
        .songs
        .iter()
        .enumerate()
        .map(|(index, song)| RankingEntry {
            path: Some(format!(
                "indexers/{ID}/rankings/{}/entries/{}",
                rip.id,
                index + 1
            )),
            display_name: Some(song.title.clone()),
            r#type: Some(Type::SONG.into()),
            position: Some(number(index + 1)),
            artist: Some(song.artist.clone()),
            pack_display_name: Some(song.pack.clone()),
            ..RankingEntry::default()
        })
        .collect::<Vec<_>>();
    let ranking = Ranking {
        path: Some(format!("indexers/{ID}/rankings/{}", rip.id)),
        update_time: timestamp_from_millis(rip.at).into(),
        display_name: Some(format!("Random songs, level {} to {}", rip.lo, rip.hi)),
        description: Some(rip_description(rip)),
        entry_type: Some(Type::SONG.into()),
        entry_count: Some(number(entries.len())),
        page_url: Some(SITE.to_owned()),
        ..Ranking::default()
    };
    RankingList {
        ranking,
        entries,
        levels: std::collections::HashMap::new(),
        releases: std::collections::HashMap::new(),
        ..RankingList::default()
    }
}

fn rip_description(rip: &Rip) -> String {
    let eras = if rip.eras.is_empty() {
        "any era".to_owned()
    } else {
        format!("the eras {}", rip.eras.join(", "))
    };
    let authors = if rip.authors.is_empty() {
        "any step artist".to_owned()
    } else {
        format!("the step artists {}", rip.authors.join(", "))
    };
    format!(
        "Random songs from level {} to {}, chosen from {} and {}. The order is that of the site, and there is no score.",
        rip.lo, rip.hi, eras, authors
    )
}
