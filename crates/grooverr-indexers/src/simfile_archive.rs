//! `Simfile Archive`. Its packs are one JSON catalogue and its files are on the same host.

use grooverr_proto::v1::{Release, release::Type};
use serde::Deserialize;

use async_trait::async_trait;

use crate::{
    Failure, Http, Indexer, Info, PackList, Provides, Want, name_matches, page_url, parse_json,
};

pub(crate) const ID: &str = "simfile-archive";

pub(crate) static INFO: Info = Info {
    id: ID,
    display_name: "Simfile Archive",
    site_url: "https://simfilearchive.dev/",
    base_url: "https://simfilearchive.dev/",
    provides: &[Provides::RELEASES],
    song_archives: false,
};

pub(crate) struct SimfileArchive(Http);

pub(crate) fn new(http: Http) -> Box<dyn Indexer> {
    Box::new(SimfileArchive(http))
}

#[async_trait]
impl Indexer for SimfileArchive {
    fn info(&self) -> &'static Info {
        &INFO
    }

    async fn test(&self) -> Result<(), Failure> {
        let http = &self.0;
        catalog(http).await.map(|_| ())
    }

    async fn list(&self, want: Want<'_>) -> Result<PackList, Failure> {
        let http = &self.0;
        let releases: Vec<Release> = (match want {
            Want::Pack(_) => Ok(Vec::new()),
            Want::Search(words) => Ok(catalog(http)
                .await?
                .into_iter()
                .filter(|release| {
                    name_matches(release.display_name.as_deref().unwrap_or_default(), words)
                })
                .collect()),
            Want::Newest | Want::AllPacks => catalog(http).await,
        })?;
        Ok(PackList::from(releases))
    }

    async fn get(&self, release_id: &str) -> Result<Release, Failure> {
        let http = &self.0;
        let path = format!("indexers/{ID}/releases/{release_id}");
        catalog(http)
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

async fn catalog(http: &Http) -> Result<Vec<Release>, Failure> {
    let text = http.get_text("/catalog.json", MAX_BODY_BYTES).await?;
    let catalog: Catalog = parse_json(&text, "Simfile Archive")?;
    if catalog.packs.is_empty() {
        return Err(Failure::Changed("Simfile Archive has no packs.".to_owned()));
    }
    Ok(catalog
        .packs
        .into_iter()
        .filter(|pack| offered(&pack.file))
        .map(|pack| release(http.base(), pack))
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
