//! `itgcontent.net`. Its step artists and their scores.

use grooverr_proto::v1::StepArtist;
use serde::Deserialize;

use async_trait::async_trait;

use crate::{Failure, Http, Info, PackList, Provides, SiteReader, Want, parse_json};

pub(crate) const ID: &str = "itgcontent";
const SITE: &str = "https://itgcontent.net/";

pub(crate) static INFO: Info = Info {
    id: ID,
    display_name: "itgcontent.net",
    site_url: SITE,
    base_url: SITE,
    provides: &[Provides::STEP_ARTISTS],
};

pub(crate) struct ItgContent(Http);

pub(crate) fn new(http: Http) -> Box<dyn SiteReader> {
    Box::new(ItgContent(http))
}

const MAX_BODY_BYTES: usize = 4 * 1024 * 1024;

#[async_trait]
impl SiteReader for ItgContent {
    fn info(&self) -> &'static Info {
        &INFO
    }

    async fn test(&self) -> Result<(), Failure> {
        let http = &self.0;
        let text = http
            .get_text("/booster/authors.json", MAX_BODY_BYTES)
            .await?;
        let _: Authors = parse_json(&text, "itgcontent.net")?;
        Ok(())
    }

    async fn list(&self, want: Want<'_>) -> Result<PackList, Failure> {
        if want != Want::AllPacks {
            return Err(Failure::NotFound);
        }
        let text = self
            .0
            .get_text("/booster/authors.json", MAX_BODY_BYTES)
            .await?;
        let authors: Authors = parse_json(&text, "itgcontent.net")?;
        let step_artist = |author: Author| StepArtist {
            display_name: Some(author.name),
            itgcontent_score: Some(author.score),
            ..StepArtist::default()
        };
        Ok(PackList {
            step_artists: authors.authors.into_iter().map(step_artist).collect(),
            ..PackList::default()
        })
    }
}

#[derive(Deserialize)]
struct Authors {
    authors: Vec<Author>,
}

#[derive(Deserialize)]
struct Author {
    name: String,
    score: f64,
}
