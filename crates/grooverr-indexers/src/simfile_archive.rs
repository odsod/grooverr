//! `Simfile Archive`. Its packs are one JSON catalogue and its files are on the same host.

use grooverr_proto::v1::{Release, release::Type};
use serde::Deserialize;

use crate::{Client, Failure, Want, name_matches, page_url, parse_json};

pub(crate) const ID: &str = "simfile-archive";
const MAX_BODY_BYTES: usize = 4 * 1024 * 1024;

#[derive(Deserialize)]
struct Catalog {
    packs: Vec<Pack>,
}

#[derive(Deserialize)]
struct Pack {
    id: String,
    name: String,
    songs: Option<i32>,
    file: String,
    bytes: i64,
}

pub(crate) async fn list(
    client: &Client,
    base: &str,
    want: Want<'_>,
    cookie: Option<&str>,
) -> Result<Vec<Release>, Failure> {
    match want {
        Want::Pack(_) => Ok(Vec::new()),
        Want::Search(words) => Ok(catalog(client, base, cookie)
            .await?
            .into_iter()
            .filter(|release| {
                name_matches(release.display_name.as_deref().unwrap_or_default(), words)
            })
            .collect()),
        Want::Newest | Want::AllPacks => catalog(client, base, cookie).await,
    }
}

pub(crate) async fn get(
    client: &Client,
    base: &str,
    release_id: &str,
    cookie: Option<&str>,
) -> Result<Release, Failure> {
    let path = format!("indexers/{ID}/releases/{release_id}");
    catalog(client, base, cookie)
        .await?
        .into_iter()
        .find(|release| release.path.as_deref() == Some(path.as_str()))
        .ok_or(Failure::NotFound)
}

pub(crate) async fn test(client: &Client, base: &str, cookie: Option<&str>) -> Result<(), Failure> {
    catalog(client, base, cookie).await.map(|_| ())
}

pub(crate) async fn download(
    client: &Client,
    release: &Release,
) -> Result<crate::Download, Failure> {
    let url = release.page_url.as_deref().ok_or(Failure::NotFound)?;
    client.download_url(url).await
}

async fn catalog(
    client: &Client,
    base: &str,
    cookie: Option<&str>,
) -> Result<Vec<Release>, Failure> {
    let text = client
        .get_text(base, "/catalog.json", cookie, MAX_BODY_BYTES)
        .await?;
    let catalog: Catalog = parse_json(&text, "Simfile Archive")?;
    if catalog.packs.is_empty() {
        return Err(Failure::Changed("Simfile Archive has no packs.".to_owned()));
    }
    Ok(catalog
        .packs
        .into_iter()
        .filter(|pack| offered(&pack.file))
        .map(|pack| release(base, pack))
        .collect())
}

fn offered(file: &str) -> bool {
    std::path::Path::new(file)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            extension.eq_ignore_ascii_case("zip") || extension.eq_ignore_ascii_case("smzip")
        })
}

fn release(base: &str, pack: Pack) -> Release {
    let file = pack.file.trim_start_matches('/');
    Release {
        path: Some(format!("indexers/{ID}/releases/pack-{}", pack.id)),
        display_name: Some(pack.name),
        r#type: Some(Type::PACK.into()),
        size_bytes: Some(pack.bytes),
        page_url: Some(page_url(base, &format!("/{file}"))),
        song_count: pack.songs,
        ..Release::default()
    }
}
