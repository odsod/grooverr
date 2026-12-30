//! A plain web folder of pack zips. Its parser names no site.

use std::{cmp::Reverse, collections::HashSet};

use buffa_types::google::protobuf::Timestamp;
use grooverr_core::id;
use grooverr_proto::v1::{Release, release::Type};
use percent_encoding::percent_decode_str;
use scraper::Html;

use crate::{Client, Failure, Want, href, name_matches, page_url, selector, timestamp};

pub(crate) const ID: &str = "reenigne";
const MAX_BODY_BYTES: usize = 8 * 1024 * 1024;
const NEWEST_COUNT: usize = 200;

pub(crate) async fn list(
    client: &Client,
    base: &str,
    want: Want<'_>,
    cookie: Option<&str>,
) -> Result<Vec<Release>, Failure> {
    match want {
        Want::Newest => {
            let mut releases = folder(client, base, cookie).await?;
            releases.sort_by_key(|release| {
                Reverse(release.publish_time.as_option().map(|time| time.seconds))
            });
            releases.truncate(NEWEST_COUNT);
            Ok(releases)
        }
        Want::Search(words) => Ok(folder(client, base, cookie)
            .await?
            .into_iter()
            .filter(|release| {
                name_matches(release.display_name.as_deref().unwrap_or_default(), words)
            })
            .collect()),
        Want::Pack(_) => Ok(Vec::new()),
        Want::AllPacks => folder(client, base, cookie).await,
    }
}

pub(crate) async fn get(
    client: &Client,
    base: &str,
    release_id: &str,
    cookie: Option<&str>,
) -> Result<Release, Failure> {
    let path = format!("indexers/{ID}/releases/{release_id}");
    folder(client, base, cookie)
        .await?
        .into_iter()
        .find(|release| release.path.as_deref() == Some(path.as_str()))
        .ok_or(Failure::NotFound)
}

pub(crate) async fn test(client: &Client, base: &str, cookie: Option<&str>) -> Result<(), Failure> {
    folder(client, base, cookie).await.map(|_| ())
}

pub(crate) async fn download(
    client: &Client,
    release: &Release,
) -> Result<crate::Download, Failure> {
    let url = release.page_url.as_deref().ok_or(Failure::NotFound)?;
    client.download_url(url).await
}

async fn folder(
    client: &Client,
    base: &str,
    cookie: Option<&str>,
) -> Result<Vec<Release>, Failure> {
    let html = client.get_text(base, "/", cookie, MAX_BODY_BYTES).await?;
    parse_folder(&html, base).map_err(Failure::Changed)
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
