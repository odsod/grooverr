//! `ddrpad.com`. A few packs on a page without a list for programs, so the list is here (ADR-0009). The files are on Google Drive.

use async_trait::async_trait;
use grooverr_proto::v1::{Release, release::Type};

use crate::{
    Download, Failure, Http, Info, PackList, Provides, SiteReader, Want, name_matches, release_path,
};

pub(crate) const ID: &str = "ddrpad";

pub(crate) static INFO: Info = Info {
    id: ID,
    display_name: "ddrpad.com",
    site_url: "https://ddrpad.com/pages/stepmania",
    base_url: "https://drive.google.com/",
    provides: &[Provides::RELEASES],
};

struct Pack {
    id: &'static str,
    /// As `StepManiaOnline` has it, so that both are one publication.
    name: &'static str,
    songs: i32,
    bytes: i64,
    /// The ID on Google Drive.
    file: &'static str,
}

/// Only those where this copy is better than that of `StepManiaOnline`, because the order of the sites is for all packs (ADR-0009).
static PACKS: &[Pack] = &[
    Pack {
        id: "2nd-club-2",
        name: "Dance Dance Revolution 2ndMIX CLUB VERSION 2 (AC) (JP)",
        songs: 38,
        bytes: 100_964_831,
        file: "1LCckVpxrZkgqNzzHFVtaOyczPFTwfTyl",
    },
    Pack {
        id: "5th",
        name: "Dance Dance Revolution 5thMIX (AC) (JP)",
        songs: 40,
        bytes: 139_484_270,
        file: "1Z0RAHrbsZttvT7-gHmesBt3J1zSezbbT",
    },
    Pack {
        id: "max",
        name: "DDRMAX -Dance Dance Revolution 6thMIX- (AC) (JP)",
        songs: 54,
        bytes: 162_687_462,
        file: "1yA6As910kou-zkhYTACQOt1vqXX0veRF",
    },
    Pack {
        id: "supernova-2",
        name: "Dance Dance Revolution SuperNOVA2 (AC)",
        songs: 74,
        bytes: 521_327_591,
        file: "1gzlc2FC6uLR1Krw0_3VHvfvuUTf46VkT",
    },
    Pack {
        id: "x3",
        name: "Dance Dance Revolution X3 VS 2ndMIX (AC) (JP)",
        songs: 87,
        bytes: 325_093_502,
        file: "136kfTvfTFGEzKKrEpI-RalX7X2eBK6rz",
    },
    Pack {
        id: "a",
        name: "DanceDanceRevolution A (AC)",
        songs: 151,
        bytes: 2_597_514_407,
        file: "1nTJVMxymhVIThE-4cyVUOKhwl3O3VxBx",
    },
];

pub(crate) struct Ddrpad(Http);

pub(crate) fn new(http: Http) -> Box<dyn SiteReader> {
    Box::new(Ddrpad(http))
}

#[async_trait]
impl SiteReader for Ddrpad {
    fn info(&self) -> &'static Info {
        &INFO
    }

    /// Asks for the first byte of one file.
    async fn test(&self) -> Result<(), Failure> {
        let first = self.releases().next().ok_or(Failure::NotFound)?;
        let link = first.page_url.unwrap_or_default();
        self.0.file(&link, Some("bytes=0-0")).await.map(|_| ())
    }

    async fn list(&self, want: Want<'_>) -> Result<PackList, Failure> {
        let releases: Vec<Release> = match want {
            Want::Pack(_) => Vec::new(),
            Want::Search(words) => self
                .releases()
                .filter(|release| {
                    name_matches(release.display_name.as_deref().unwrap_or_default(), words)
                })
                .collect(),
            Want::Newest | Want::AllPacks => self.releases().collect(),
        };
        Ok(PackList::from(releases))
    }

    async fn get(&self, release_id: &str) -> Result<Release, Failure> {
        let path = release_path(ID, release_id);
        self.releases()
            .find(|release| release.path.as_deref() == Some(path.as_str()))
            .ok_or(Failure::NotFound)
    }

    async fn download(&self, release: &Release) -> Result<Download, Failure> {
        let url = release.page_url.as_deref().ok_or(Failure::NotFound)?;
        self.0.download_url(url).await
    }
}

impl Ddrpad {
    fn releases(&self) -> impl Iterator<Item = Release> {
        PACKS.iter().map(|pack| Release {
            path: Some(release_path(ID, format_args!("pack-{}", pack.id))),
            display_name: Some(pack.name.to_owned()),
            r#type: Some(Type::PACK.into()),
            size_bytes: Some(pack.bytes),
            page_url: Some(self.0.page_url(&format!("/file/d/{}/view", pack.file))),
            song_count: Some(pack.songs),
            ..Release::default()
        })
    }
}
