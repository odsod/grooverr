//! The saved answers of one site that the catalogue joins.

use std::collections::HashMap;

use grooverr_indexers::RankingList;
use grooverr_proto::v1::Release;

/// The saved answers of one site that are joined into the catalogue.
#[derive(Debug, Default)]
pub struct Site {
    /// The full list of packs.
    pub releases: Vec<Release>,
    /// The newest packs, which have dates that some full lists lack. Songs are left out.
    pub newest: Vec<Release>,
    /// The rankings of the site.
    pub rankings: Vec<RankingList>,
    /// Tags of packs, by the path of their release.
    pub tags: HashMap<String, Vec<String>>,
}
