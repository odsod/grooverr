//! The saved answers of one site that the catalogue joins.

use std::collections::HashMap;

use grooverr_indexers::{ChartSong, RankingList, SitePack};
use grooverr_proto::v1::{LevelCount, Release, StepArtist};

/// The saved answers of one site that are joined into the catalogue.
#[derive(Debug, Default)]
pub struct Site {
    /// The path of the indexer.
    pub path: String,
    /// The full list of packs.
    pub releases: Vec<Release>,
    /// The newest packs, which have dates that some full lists lack. Songs are left out.
    pub newest: Vec<Release>,
    /// What the site knows of packs, also of those that it does not offer.
    pub packs: Vec<SitePack>,
    /// What the site knows of step artists.
    pub step_artists: Vec<StepArtist>,
    /// The rankings of the site.
    pub rankings: Vec<RankingList>,
    /// Tags of packs, by the path of their release.
    pub tags: HashMap<String, Vec<String>>,
    /// Levels of a pack from its saved page, by the path of its release.
    pub pack_levels: HashMap<String, Vec<LevelCount>>,
    /// Songs and charts of packs, by the ID of the pack at the site.
    pub chart_songs: HashMap<String, Vec<ChartSong>>,
}
