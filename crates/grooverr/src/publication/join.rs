//! The pure join of saved answers into publications (ADR-0037).

use std::collections::{BTreeSet, HashMap};

use crate::{server::catalogue::Site, step_artist};
use buffa_types::google::protobuf::Timestamp;
use grooverr_core::id::{from_name_alone, sha256};
use grooverr_indexers::packs_sheet::{self, Sheet};
use grooverr_proto::v1::{
    Publication, RankingEntry, Release, publication::Level, release::Type as ReleaseType,
};

use super::corrections;

struct Offer<'a> {
    release: &'a Release,
    publish_time: Option<&'a Timestamp>,
}

struct Ranking<'a> {
    site: usize,
    path: &'a str,
    entry: &'a RankingEntry,
    levels: &'a [Level],
}

struct Builder<'a> {
    slug: String,
    offers: Vec<(usize, Offer<'a>)>,
    rankings: Vec<Ranking<'a>>,
    raw_tags: Vec<String>,
}

impl Builder<'_> {
    fn free(&self, site: usize) -> bool {
        self.offers.iter().all(|(s, _)| *s != site)
    }

    fn name(&self) -> Option<&str> {
        self.offers
            .first()
            .and_then(|(_, offer)| offer.release.display_name.as_deref())
    }

    fn count_matches(&self, count: Option<i32>) -> bool {
        count.is_some()
            && self
                .offers
                .iter()
                .any(|(_, o)| o.release.song_count == count)
    }
}

fn choose(
    builders: &[Builder<'_>],
    candidates: &[usize],
    name: &str,
    count: Option<i32>,
    site: Option<usize>,
) -> Option<usize> {
    let free = candidates
        .iter()
        .copied()
        .filter(|index| site.is_none_or(|site| builders[*index].free(site)))
        .collect::<Vec<_>>();
    let named = free
        .iter()
        .copied()
        .filter(|index| builders[*index].name() == Some(name))
        .collect::<Vec<_>>();
    let same_count = |index: &usize| builders[*index].count_matches(count);
    if named.is_empty() {
        free.iter()
            .copied()
            .find(same_count)
            .or_else(|| free.first().copied())
    } else {
        named
            .iter()
            .copied()
            .find(same_count)
            .or_else(|| named.first().copied())
    }
}

struct Context<'a> {
    sheet_authors: HashMap<String, Vec<String>>,
    sheet_tags: HashMap<String, Vec<String>>,
    release_authors: HashMap<String, Vec<String>>,
    names: &'a HashMap<String, String>,
}

impl<'a> Context<'a> {
    fn new(sites: &[Site], sheet: &Sheet, names: &'a HashMap<String, String>) -> Self {
        let mut sheet_authors = HashMap::<String, Vec<String>>::new();
        let mut sheet_tags = HashMap::<String, Vec<String>>::new();
        for pack in &sheet.packs {
            let slug = from_name_alone(&pack.pack);
            sheet_authors
                .entry(slug.clone())
                .or_default()
                .extend(pack.authors.iter().cloned());
            sheet_tags
                .entry(slug)
                .or_default()
                .extend(pack.tags.iter().cloned());
        }
        let mut release_authors = HashMap::<String, Vec<String>>::new();
        for site in sites {
            for release in site.releases.iter().chain(&site.newest) {
                let Some(path) = release.path.as_deref() else {
                    continue;
                };
                if !is_pack(release) {
                    continue;
                }
                if let Some(credit) = release.credit.as_deref() {
                    let names = packs_sheet::split_names(credit);
                    if !names.is_empty() {
                        release_authors
                            .entry(path.to_owned())
                            .or_default()
                            .extend(names);
                    }
                }
            }
        }
        Self {
            sheet_authors,
            sheet_tags,
            release_authors,
            names,
        }
    }
}

/// Joins the saved releases and rankings of the sites that are on, in the order of `indexer::list`.
///
/// The order decides which site gives each fact and the first release.
#[must_use]
pub(crate) fn join_with(
    sites: &[Site],
    sheet: &Sheet,
    names: &HashMap<String, String>,
) -> Vec<Publication> {
    let context = Context::new(sites, sheet, names);
    let (mut builders, mut by_slug) = (
        Vec::<Builder<'_>>::new(),
        HashMap::<String, Vec<usize>>::new(),
    );
    for (site, source) in sites.iter().enumerate() {
        for offer in pack_offers(source) {
            let release = offer.release;
            let Some(name) = release
                .display_name
                .as_deref()
                .filter(|name| !name.is_empty())
            else {
                continue;
            };
            let base = from_name_alone(name);
            let tags = release
                .path
                .as_deref()
                .and_then(|path| source.tags.get(path))
                .cloned()
                .unwrap_or_default();
            let candidates = by_slug.entry(base.clone()).or_default();
            if let Some(index) = choose(&builders, candidates, name, release.song_count, Some(site))
            {
                builders[index].offers.push((site, offer));
                builders[index].raw_tags.extend(tags);
                continue;
            }
            let slug = if candidates.is_empty() {
                base.clone()
            } else {
                let path = release.path.as_deref().unwrap_or(name);
                format!("{base}-{}", &sha256(path.as_bytes())[..6])
            };
            candidates.push(builders.len());
            builders.push(Builder {
                slug,
                offers: vec![(site, offer)],
                rankings: Vec::new(),
                raw_tags: tags,
            });
        }
    }
    for (site, source) in sites.iter().enumerate() {
        for list in &source.rankings {
            for entry in &list.entries {
                if entry.r#type.and_then(|kind| kind.as_known())
                    != Some(grooverr_proto::v1::ranking_entry::Type::PACK)
                {
                    continue;
                }
                let Some(name) = entry.display_name.as_deref() else {
                    continue;
                };
                let Some(indices) = by_slug.get(&from_name_alone(name)) else {
                    continue;
                };
                let index =
                    choose(&builders, indices, name, entry.song_count, None).unwrap_or(indices[0]);
                let Some((path, _)) = entry
                    .path
                    .as_deref()
                    .and_then(|path| path.split_once("/entries/"))
                else {
                    continue;
                };
                let levels = entry
                    .path
                    .as_deref()
                    .and_then(|path| list.levels.get(path))
                    .map_or(&[][..], Vec::as_slice);
                builders[index].rankings.push(Ranking {
                    site,
                    path,
                    entry,
                    levels,
                });
            }
        }
    }
    builders
        .into_iter()
        .map(|builder| build(builder, &context))
        .collect()
}

#[cfg(test)]
fn join(sites: &[Site]) -> Vec<Publication> {
    join_with(sites, &Sheet::default(), &HashMap::new())
}

fn pack_offers(site: &Site) -> Vec<Offer<'_>> {
    let dates = site
        .newest
        .iter()
        .filter(|release| is_pack(release) && release.publish_time.is_set())
        .filter_map(|release| Some((release.path.as_deref()?, release.publish_time.as_option()?)))
        .collect::<HashMap<_, _>>();
    let mut seen = std::collections::HashSet::new();
    site.releases
        .iter()
        .chain(&site.newest)
        .filter_map(|release| {
            let path = release.path.as_deref()?;
            if !is_pack(release) || !seen.insert(path) {
                return None;
            }
            let publish_time = earliest(release.publish_time.as_option(), dates.get(path).copied());
            Some(Offer {
                release,
                publish_time,
            })
        })
        .collect()
}

fn is_pack(release: &Release) -> bool {
    release.r#type.and_then(|kind| kind.as_known()) == Some(ReleaseType::PACK)
}

fn earliest<'a>(
    first: Option<&'a Timestamp>,
    second: Option<&'a Timestamp>,
) -> Option<&'a Timestamp> {
    match (first, second) {
        (Some(first), Some(second)) => Some(
            if (first.seconds, first.nanos) <= (second.seconds, second.nanos) {
                first
            } else {
                second
            },
        ),
        (first, second) => first.or(second),
    }
}

fn build(mut builder: Builder<'_>, context: &Context<'_>) -> Publication {
    let mut publication = Publication {
        path: Some(format!("publications/{}", builder.slug)),
        ..Publication::default()
    };
    for (_, offer) in &builder.offers {
        let release = offer.release;
        if publication.display_name.is_none() {
            publication.display_name.clone_from(&release.display_name);
        }
        if publication.song_count.is_none() {
            publication.song_count = release.song_count;
        }
        if let Some(time) =
            earliest(publication.publish_time.as_option(), offer.publish_time).cloned()
        {
            publication.publish_time = Some(time).into();
        }
        if publication.steps_types.is_empty() {
            for kind in &release.steps_types {
                if !publication.steps_types.contains(kind) {
                    publication.steps_types.push(*kind);
                }
            }
        }
    }
    builder
        .rankings
        .sort_by_key(|r| (r.site, r.path, r.entry.position.unwrap_or(i32::MAX)));
    if publication.song_count.is_none() {
        publication.song_count = builder.rankings.iter().find_map(|r| r.entry.song_count);
    }
    let base = publication
        .display_name
        .as_deref()
        .map_or_default(from_name_alone);
    let mut raw_tags = builder.raw_tags.clone();
    if let Some(tags) = context.sheet_tags.get(&base) {
        raw_tags.extend(tags.iter().cloned());
    }
    publication.tags = normalize_tags(&raw_tags);
    let mut authors = context
        .sheet_authors
        .get(&base)
        .into_iter()
        .flatten()
        .map(String::as_str)
        .collect::<Vec<_>>();
    for (_, offer) in &builder.offers {
        if let Some(path) = offer.release.path.as_deref()
            && let Some(names) = context.release_authors.get(path)
        {
            authors.extend(names.iter().map(String::as_str));
        }
    }
    publication.step_artists = step_artist::resolve(context.names, &authors);
    if let Some(ranking) = builder.rankings.iter().find(|r| !r.levels.is_empty()) {
        publication.levels = ranking.levels.to_vec();
    }
    publication
        .levels
        .sort_by_key(|level| level.level.unwrap_or(i32::MAX));
    if publication.steps_types.is_empty() {
        for level in &publication.levels {
            if let Some(kind) = level.steps_type
                && !publication.steps_types.contains(&kind)
            {
                publication.steps_types.push(kind);
            }
        }
    }
    // Those with a file come first. The order of the indexers stays inside each group.
    let (mut with_file, mut without_file) = (Vec::new(), Vec::new());
    for (_, offer) in &builder.offers {
        let path = offer.release.path.clone().unwrap_or_default();
        if offer.release.size_bytes.is_some() {
            with_file.push(path);
        } else {
            without_file.push(path);
        }
    }
    with_file.extend(without_file);
    publication.releases = with_file;
    publication.ranking_entries = builder
        .rankings
        .into_iter()
        .map(|r| {
            let mut entry = r.entry.clone();
            entry.pack = None;
            entry
        })
        .collect();
    publication
}

fn normalize_tags(raw: &[String]) -> Vec<String> {
    let mut tags = BTreeSet::new();
    for value in raw {
        for word in value.split([',', ';']) {
            let word = word.trim();
            if word.is_empty() || !word.chars().any(char::is_alphanumeric) {
                continue;
            }
            let slug = from_name_alone(word);
            if let Some((_, meanings)) = corrections::TAG_SYNONYMS
                .iter()
                .find(|(known, _)| *known == slug)
            {
                for meaning in *meanings {
                    tags.insert((*meaning).to_owned());
                }
            } else {
                tags.insert(slug);
            }
        }
    }
    tags.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use grooverr_indexers::RankingList;
    use grooverr_proto::v1::{
        Ranking, StepsType, ranking_entry::Type as EntryType, release::Type as ReleaseType,
    };

    use super::*;

    fn pack(indexer: &str, id: u64, name: &str, count: Option<i32>) -> Release {
        Release {
            path: Some(format!("indexers/{indexer}/releases/pack-{id}")),
            display_name: Some(name.to_owned()),
            r#type: Some(ReleaseType::PACK.into()),
            song_count: count,
            size_bytes: Some(1000),
            ..Release::default()
        }
    }

    fn site(_indexer: &str, releases: Vec<Release>) -> Site {
        Site {
            releases,
            ..Site::default()
        }
    }

    #[test]
    fn one_pack_on_two_sites_is_one_publication() {
        let mut first = pack("stepmania-online", 1, "G. Rosewood", Some(3));
        first.publish_time = Some(Timestamp {
            seconds: 10,
            ..Timestamp::default()
        })
        .into();
        let second = pack("etterna-online", 2, "G. Rosewood!", None);
        let publications = join(&[
            site("stepmania-online", vec![first]),
            site("etterna-online", vec![second]),
        ]);
        assert_eq!(publications.len(), 1);
        let publication = &publications[0];
        assert_eq!(publication.path.as_deref(), Some("publications/g-rosewood"));
        assert_eq!(publication.display_name.as_deref(), Some("G. Rosewood"));
        assert_eq!(publication.song_count, Some(3));
        assert_eq!(
            publication.releases,
            [
                "indexers/stepmania-online/releases/pack-1",
                "indexers/etterna-online/releases/pack-2",
            ]
        );
    }

    #[test]
    fn a_site_with_two_packs_of_one_slug_keeps_them_apart() {
        let first = pack("one", 1, "Same Pack", Some(2));
        let second = pack("one", 2, "Same Pack", Some(5));
        let other = pack("two", 9, "Same Pack", Some(5));
        let publications = join(&[site("one", vec![first, second]), site("two", vec![other])]);
        assert_eq!(publications.len(), 2);
        assert_eq!(
            publications[0].path.as_deref(),
            Some("publications/same-pack")
        );
        assert_eq!(publications[0].song_count, Some(2));
        assert_eq!(
            publications[1].path.as_deref(),
            Some(
                format!(
                    "publications/same-pack-{}",
                    &sha256(b"indexers/one/releases/pack-2")[..6]
                )
                .as_str()
            )
        );
        assert_eq!(publications[1].song_count, Some(5));
        assert_eq!(
            publications[1].releases,
            [
                "indexers/one/releases/pack-2",
                "indexers/two/releases/pack-9",
            ]
        );
    }

    #[test]
    fn the_same_name_and_count_twice_on_a_site_are_two() {
        let publications = join(&[site(
            "one",
            vec![
                pack("one", 1, "Twice", Some(2)),
                pack("one", 2, "Twice", Some(2)),
            ],
        )]);
        assert_eq!(publications.len(), 2);
        assert_eq!(publications[0].path.as_deref(), Some("publications/twice"));
        assert!(
            publications[1]
                .path
                .as_deref()
                .unwrap()
                .starts_with("publications/twice-")
        );
    }

    #[test]
    fn different_counts_on_different_sites_are_one_publication() {
        let publications = join(&[
            site("one", vec![pack("one", 1, "Pack", Some(2))]),
            site("two", vec![pack("two", 2, "Pack", Some(5))]),
        ]);
        assert_eq!(publications.len(), 1);
        assert_eq!(publications[0].song_count, Some(2));
        assert_eq!(publications[0].releases.len(), 2);
    }

    #[test]
    fn facts_come_from_the_first_site_that_knows_them() {
        let mut one = pack("one", 1, "Pack", None);
        one.steps_types = vec![StepsType::DANCE_SINGLE.into()];
        let mut two = pack("two", 2, "Pack", Some(4));
        two.publish_time = Some(Timestamp {
            seconds: 5,
            ..Timestamp::default()
        })
        .into();
        let entry = RankingEntry {
            path: Some("indexers/one/rankings/popular/entries/1".to_owned()),
            display_name: Some("Pack".to_owned()),
            r#type: Some(EntryType::PACK.into()),
            position: Some(1),
            song_count: Some(9),
            ..RankingEntry::default()
        };
        let levels = vec![Level {
            steps_type: Some(StepsType::DANCE_DOUBLE.into()),
            level: Some(9),
            chart_count: Some(3),
            ..Level::default()
        }];
        let mut one_site = site("one", vec![one]);
        one_site.rankings = vec![RankingList {
            ranking: Ranking::default(),
            entries: vec![entry],
            levels: HashMap::from([(
                "indexers/one/rankings/popular/entries/1".to_owned(),
                levels.clone(),
            )]),
            releases: HashMap::new(),
            ..RankingList::default()
        }];
        let publications = join(&[one_site, site("two", vec![two])]);
        let publication = &publications[0];
        assert_eq!(publication.song_count, Some(4));
        assert_eq!(
            publication
                .publish_time
                .as_option()
                .map(|time| time.seconds),
            Some(5)
        );
        assert_eq!(
            publication
                .steps_types
                .iter()
                .filter_map(buffa::EnumValue::as_known)
                .collect::<Vec<_>>(),
            vec![StepsType::DANCE_SINGLE]
        );
        assert_eq!(publication.levels, levels);
        assert_eq!(publication.ranking_entries.len(), 1);
    }

    #[test]
    fn newest_gives_the_date_and_its_packs_count() {
        let mut newest = pack("one", 2, "Newest Only", Some(1));
        newest.publish_time = Some(Timestamp {
            seconds: 7,
            ..Timestamp::default()
        })
        .into();
        let mut song = pack("one", 3, "Newest Only", Some(1));
        song.r#type = Some(ReleaseType::SONG.into());
        let mut one = site("one", vec![pack("one", 1, "Older", Some(2))]);
        one.newest = vec![newest, song];
        let publications = join(&[one]);
        assert_eq!(publications.len(), 2);
        let newest = publications
            .iter()
            .find(|publication| publication.display_name.as_deref() == Some("Newest Only"))
            .unwrap();
        assert_eq!(
            newest.publish_time.as_option().map(|time| time.seconds),
            Some(7)
        );
    }

    #[test]
    fn releases_with_a_file_come_first() {
        let mut with_file = pack("one", 1, "Pack", Some(1));
        with_file.path = Some("indexers/one/releases/pack-1".to_owned());
        let mut without = pack("two", 2, "Pack", Some(1));
        without.size_bytes = None;
        let publications = join(&[site("two", vec![without]), site("one", vec![with_file])]);
        assert_eq!(
            publications[0].releases,
            [
                "indexers/one/releases/pack-1",
                "indexers/two/releases/pack-2",
            ]
        );
    }

    #[test]
    fn the_earliest_date_any_site_says_wins() {
        let mut first = pack("one", 1, "Pack", Some(1));
        first.publish_time = Some(Timestamp {
            seconds: 20,
            ..Timestamp::default()
        })
        .into();
        let mut second = pack("two", 2, "Pack", Some(1));
        second.publish_time = Some(Timestamp {
            seconds: 10,
            ..Timestamp::default()
        })
        .into();
        let publications = join(&[site("one", vec![first]), site("two", vec![second])]);
        assert_eq!(
            publications[0]
                .publish_time
                .as_option()
                .map(|time| time.seconds),
            Some(10)
        );
    }

    #[test]
    fn packs_and_ranking_lines_choose_by_exact_name_then_count() {
        let one = site(
            "one",
            vec![
                pack("one", 1, "In The Groove Rebirth", Some(5)),
                pack("one", 2, "In The Groove Rebirth +", Some(4)),
            ],
        );
        let two = site(
            "two",
            vec![
                pack("two", 3, "In The Groove Rebirth +", Some(5)),
                pack("two", 4, "In The Groove Rebirth", Some(4)),
            ],
        );
        let mut three = site("three", vec![]);
        three.rankings = vec![RankingList {
            ranking: Ranking::default(),
            entries: vec![
                RankingEntry {
                    path: Some("indexers/three/rankings/popular/entries/1".to_owned()),
                    display_name: Some("In The Groove Rebirth +".to_owned()),
                    r#type: Some(EntryType::PACK.into()),
                    position: Some(1),
                    song_count: Some(5),
                    ..RankingEntry::default()
                },
                RankingEntry {
                    path: Some("indexers/three/rankings/popular/entries/2".to_owned()),
                    display_name: Some("In The Groove Rebirth".to_owned()),
                    r#type: Some(EntryType::PACK.into()),
                    position: Some(2),
                    song_count: Some(4),
                    ..RankingEntry::default()
                },
            ],
            levels: HashMap::new(),
            releases: HashMap::new(),
            ..RankingList::default()
        }];
        let publications = join(&[one, two, three]);
        assert_eq!(publications.len(), 2);
        let base = publications
            .iter()
            .find(|publication| {
                publication.path.as_deref() == Some("publications/in-the-groove-rebirth")
            })
            .unwrap();
        assert_eq!(base.display_name.as_deref(), Some("In The Groove Rebirth"));
        assert_eq!(
            base.releases,
            [
                "indexers/one/releases/pack-1",
                "indexers/two/releases/pack-4",
            ]
        );
        assert_eq!(
            base.ranking_entries[0].path.as_deref(),
            Some("indexers/three/rankings/popular/entries/2")
        );
        let plus = publications
            .iter()
            .find(|publication| {
                publication.path.as_deref() != Some("publications/in-the-groove-rebirth")
            })
            .unwrap();
        assert_eq!(
            plus.display_name.as_deref(),
            Some("In The Groove Rebirth +")
        );
        assert_eq!(
            plus.releases,
            [
                "indexers/one/releases/pack-2",
                "indexers/two/releases/pack-3",
            ]
        );
        assert_eq!(
            plus.ranking_entries[0].path.as_deref(),
            Some("indexers/three/rankings/popular/entries/1")
        );
    }

    #[test]
    fn ranking_entries_join_only_packs_by_slug() {
        let one = site("one", vec![pack("one", 1, "Pack One", Some(2))]);
        let mut two = site("two", vec![]);
        two.rankings = vec![RankingList {
            ranking: Ranking::default(),
            entries: vec![
                RankingEntry {
                    path: Some("indexers/two/rankings/popular/entries/1".to_owned()),
                    display_name: Some("Pack One".to_owned()),
                    r#type: Some(EntryType::PACK.into()),
                    position: Some(1),
                    ..RankingEntry::default()
                },
                RankingEntry {
                    path: Some("indexers/two/rankings/songs/entries/2".to_owned()),
                    display_name: Some("Pack One".to_owned()),
                    r#type: Some(EntryType::SONG.into()),
                    position: Some(1),
                    ..RankingEntry::default()
                },
            ],
            levels: HashMap::new(),
            releases: HashMap::new(),
            ..RankingList::default()
        }];
        let publications = join(&[one, two]);
        assert_eq!(publications.len(), 1);
        assert_eq!(publications[0].ranking_entries.len(), 1);
        assert_eq!(
            publications[0].ranking_entries[0].path.as_deref(),
            Some("indexers/two/rankings/popular/entries/1")
        );
    }
}
