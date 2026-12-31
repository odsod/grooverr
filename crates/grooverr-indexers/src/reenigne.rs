//! A plain web folder of pack zips. Its parser names no site.

use std::{cmp::Reverse, collections::HashSet};

use buffa_types::google::protobuf::Timestamp;
use grooverr_core::id;
use grooverr_proto::v1::{Release, release::Type};
use percent_encoding::percent_decode_str;
use scraper::Html;

use async_trait::async_trait;

use crate::{
    Failure, Http, Indexer, Info, PackList, Provides, Want, href, name_matches, page_url, selector,
    timestamp,
};

pub(crate) const ID: &str = "reenigne";

pub(crate) static INFO: Info = Info {
    id: ID,
    display_name: "reenigne mirror",
    site_url: "http://mirror.reenigne.net/simfiles/",
    base_url: "http://mirror.reenigne.net/simfiles/",
    provides: &[Provides::RELEASES],
    song_archives: false,
};

pub(crate) struct Reenigne(Http);

pub(crate) fn new(http: Http) -> Box<dyn Indexer> {
    Box::new(Reenigne(http))
}

#[async_trait]
impl Indexer for Reenigne {
    fn info(&self) -> &'static Info {
        &INFO
    }

    async fn test(&self) -> Result<(), Failure> {
        let http = &self.0;
        folder(http).await.map(|_| ())
    }

    async fn list(&self, want: Want<'_>) -> Result<PackList, Failure> {
        let http = &self.0;
        let releases: Vec<Release> = (match want {
            Want::Newest => {
                let mut releases = folder(http).await?;
                releases.sort_by_key(|release| {
                    Reverse(release.publish_time.as_option().map(|time| time.seconds))
                });
                releases.truncate(NEWEST_COUNT);
                Ok(releases)
            }
            Want::Search(words) => Ok(folder(http)
                .await?
                .into_iter()
                .filter(|release| {
                    name_matches(release.display_name.as_deref().unwrap_or_default(), words)
                })
                .collect()),
            Want::Pack(_) => Ok(Vec::new()),
            Want::AllPacks => folder(http).await,
        })?;
        Ok(PackList::from(releases))
    }

    async fn get(&self, release_id: &str) -> Result<Release, Failure> {
        let http = &self.0;
        let path = format!("indexers/{ID}/releases/{release_id}");
        folder(http)
            .await?
            .into_iter()
            .find(|release| release.path.as_deref() == Some(path.as_str()))
            .ok_or(Failure::NotFound)
    }

    async fn download(&self, release: &Release) -> Result<crate::Download, Failure> {
        let http = &self.0;
        let url = release.page_url.as_deref().ok_or(Failure::NotFound)?;
        http.download_url(url).await
    }
}

const MAX_BODY_BYTES: usize = 8 * 1024 * 1024;
const NEWEST_COUNT: usize = 200;

async fn folder(http: &Http) -> Result<Vec<Release>, Failure> {
    let html = http.get_text("/", MAX_BODY_BYTES).await?;
    parse_folder(&html, http.base()).map_err(Failure::Changed)
}

fn parse_folder(html: &str, base: &str) -> Result<Vec<Release>, String> {
    let document = Html::parse_document(html);
    let anchors = selector("pre a[href]");
    let mut releases = Vec::new();
    let mut seen = HashSet::new();
    for anchor in document.select(&anchors) {
        let raw = href(&anchor);
        let decoded = percent_decode_str(raw)
            .decode_utf8()
            .map_err(|error| format!("the link `{raw}` is not text in UTF-8: {error}"))?;
        let Some(name) = decoded.strip_suffix(".zip") else {
            continue;
        };
        if name.is_empty() {
            continue;
        }
        let info = anchor
            .next_sibling()
            .and_then(|node| node.value().as_text())
            .map(|text| text.trim())
            .ok_or_else(|| unreadable(name))?;
        let (date, size) = info
            .rsplit_once(char::is_whitespace)
            .ok_or_else(|| unreadable(name))?;
        let publish_time = published_time(date.trim()).ok_or_else(|| unreadable(name))?;
        let size_bytes = size
            .trim()
            .parse::<i64>()
            .ok()
            .filter(|size| *size >= 0)
            .ok_or_else(|| unreadable(name))?;
        let path = format!("indexers/{ID}/releases/pack-{}", id::from_name(name));
        if !seen.insert(path.clone()) {
            continue;
        }
        releases.push(Release {
            path: Some(path),
            display_name: Some(name.to_owned()),
            r#type: Some(Type::PACK.into()),
            size_bytes: Some(size_bytes),
            publish_time: Some(publish_time).into(),
            page_url: Some(page_url(base, &format!("/{raw}"))),
            ..Release::default()
        });
    }
    if releases.is_empty() {
        return Err("the folder has no zip files".to_owned());
    }
    Ok(releases)
}

fn unreadable(name: &str) -> String {
    format!("the line of `{name}` cannot be read")
}

fn published_time(text: &str) -> Option<Timestamp> {
    let date = jiff::civil::DateTime::strptime("%d-%b-%Y %H:%M", text.trim()).ok()?;
    let time = date
        .to_zoned_datetime(jiff::tz::TimeZone::UTC)
        .ok()?
        .timestamp();
    timestamp(time)
}
