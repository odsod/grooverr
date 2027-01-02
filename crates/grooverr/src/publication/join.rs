//! The pure join of saved answers into publications (ADR-0037).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::{server::catalogue::SavedSite, step_artist};
use buffa_types::google::protobuf::Timestamp;
use grooverr_core::id::{from_name_alone, sha256};
use grooverr_proto::v1::{LevelCount, Publication, Release, release::Type as ReleaseType};
use grooverr_sites::{ChartSong, Sheet, SitePack, split_names};

use super::corrections;

struct Offer<'a> {
    release: &'a Release,
    publish_time: Option<&'a Timestamp>,
}

/// A publication, and the packs of the sites that it is.
pub(crate) struct Joined {
    pub(crate) publication: Publication,
    /// The path of the site and the ID there.
    pub(crate) site_packs: Vec<(String, String)>,
}

struct Builder<'a> {
    slug: String,
    offers: Vec<(usize, Offer<'a>)>,
    packs: Vec<(&'a str, &'a SitePack)>,
    raw_tags: Vec<String>,
    levels: Option<(usize, Vec<LevelCount>)>,
    songs_known: bool,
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

    fn add_levels(&mut self, site: usize, levels: impl FnOnce() -> Vec<LevelCount>) {
        if self.levels.as_ref().is_none_or(|(best, _)| site < *best) {
            let levels = levels();
            if !levels.is_empty() {
                self.levels = Some((site, levels));
            }
        }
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
    fn new(sites: &[SavedSite], sheet: &Sheet, names: &'a HashMap<String, String>) -> Self {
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
                    let names = split_names(credit);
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

/// Joins what is saved of the sites that are on, in the order of `site::list`.
///
/// The order decides which site gives each fact and the first release.
#[must_use]
pub(crate) fn join_with(
    sites: &[SavedSite],
    sheet: &Sheet,
    names: &HashMap<String, String>,
) -> Vec<Joined> {
    let context = Context::new(sites, sheet, names);
    let mut builders = Vec::<Builder<'_>>::new();
    let mut by_slug = HashMap::<String, Vec<usize>>::new();
    add_offers(sites, &mut builders, &mut by_slug);
    add_site_packs(sites, &mut builders, &by_slug);
    builders
        .into_iter()
        .map(|builder| {
            let site_packs = builder
                .packs
                .iter()
                .map(|(site, pack)| ((*site).to_owned(), pack.id.clone()))
                .collect();
            Joined {
                publication: build(builder, &context),
                site_packs,
            }
        })
        .collect()
}

fn add_offers<'a>(
    sites: &'a [SavedSite],
    builders: &mut Vec<Builder<'a>>,
    by_slug: &mut HashMap<String, Vec<usize>>,
) {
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
            let path = release.path.clone().unwrap_or_default();
            let index = if let Some(index) =
                choose(builders, candidates, name, release.song_count, Some(site))
            {
                builders[index].offers.push((site, offer));
                builders[index].raw_tags.extend(tags);
                index
            } else {
                let slug = if candidates.is_empty() {
                    base.clone()
                } else {
                    let key = release.path.as_deref().unwrap_or(name);
                    format!("{base}-{}", &sha256(key.as_bytes())[..6])
                };
                let index = builders.len();
                candidates.push(index);
                builders.push(Builder {
                    slug,
                    offers: vec![(site, offer)],
                    packs: Vec::new(),
                    raw_tags: tags,
                    levels: None,
                    songs_known: false,
                });
                index
            };
            if let Some(levels) = source.pack_levels.get(&path) {
                builders[index].songs_known = true;
                if !levels.is_empty() {
                    builders[index].add_levels(site, || levels.clone());
                }
            }
        }
    }
}

fn add_site_packs<'a>(
    sites: &'a [SavedSite],
    builders: &mut [Builder<'a>],
    by_slug: &HashMap<String, Vec<usize>>,
) {
    let by_release = builders
        .iter()
        .enumerate()
        .flat_map(|(index, builder)| {
            let paths = builder.offers.iter();
            paths.filter_map(move |(_, offer)| Some((offer.release.path.clone()?, index)))
        })
        .collect::<HashMap<_, _>>();
    for (site, source) in sites.iter().enumerate() {
        for pack in &source.packs {
            let Some(name) = pack.publication.display_name.as_deref() else {
                continue;
            };
            let release = format!("{}/releases/pack-{}", source.path, pack.id);
            let by_name = || {
                let indices = by_slug.get(&from_name_alone(name))?;
                choose(builders, indices, name, pack.publication.song_count, None)
            };
            // A pack that nobody offers is not in the catalogue.
            let Some(index) = by_release.get(&release).copied().or_else(by_name) else {
                continue;
            };
            let builder = &mut builders[index];
            if let Some(songs) = source.chart_songs.get(&pack.id) {
                builder.songs_known = true;
                builder.add_levels(site, || chart_levels(songs));
            }
            builder.add_levels(site, || pack.publication.levels.clone());
            builder.packs.push((&source.path, pack));
        }
    }
}

/// Copies the numbers that a site has. Each of these fields is of one site.
fn add_numbers(publication: &mut Publication, site: &Publication) {
    fn set<T: Copy>(field: &mut Option<T>, value: Option<T>) {
        *field = field.or(value);
    }
    fn set_all(field: &mut Vec<i32>, values: &[i32]) {
        if field.is_empty() {
            field.extend(values);
        }
    }
    set(
        &mut publication.arrowcloud_popularity,
        site.arrowcloud_popularity,
    );
    set(
        &mut publication.arrowcloud_weekly_play_count,
        site.arrowcloud_weekly_play_count,
    );
    set(
        &mut publication.arrowcloud_weekly_player_count,
        site.arrowcloud_weekly_player_count,
    );
    set_all(
        &mut publication.arrowcloud_weekly_play_counts,
        &site.arrowcloud_weekly_play_counts,
    );
    set_all(
        &mut publication.arrowcloud_weekly_player_counts,
        &site.arrowcloud_weekly_player_counts,
    );
    set(
        &mut publication.etterna_online_play_count,
        site.etterna_online_play_count,
    );
}

#[cfg(test)]
fn join(sites: &[SavedSite]) -> Vec<Publication> {
    join_with(sites, &Sheet::default(), &HashMap::new())
        .into_iter()
        .map(|joined| joined.publication)
        .collect()
}

fn pack_offers(site: &SavedSite) -> Vec<Offer<'_>> {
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

fn build(builder: Builder<'_>, context: &Context<'_>) -> Publication {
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
        // Those with a size come first in `releases`, so this is the size of the first.
        publication.size_bytes = publication.size_bytes.or(release.size_bytes);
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
    for (_, pack) in &builder.packs {
        publication.song_count = publication.song_count.or(pack.publication.song_count);
        add_numbers(&mut publication, &pack.publication);
    }
    publication.songs_known = Some(builder.songs_known);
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
    if let Some((_, levels)) = builder.levels {
        publication.levels = levels;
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
    // Those with a file come first. The order of the sites stays inside each group.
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
    publication
}

fn chart_levels(songs: &[ChartSong]) -> Vec<LevelCount> {
    let mut counts = BTreeMap::<(i32, i32), (grooverr_proto::v1::StepsType, i32)>::new();
    for song in songs {
        for chart in &song.charts {
            let (Some(kind), Some(level)) = (chart.steps_type, chart.level) else {
                continue;
            };
            if level < 0 {
                continue;
            }
            let entry = counts.entry((level, kind as i32)).or_insert((kind, 0));
            entry.1 += 1;
        }
    }
    counts
        .into_iter()
        .map(|((level, _), (steps_type, count))| LevelCount {
            steps_type: Some(steps_type.into()),
            level: Some(level),
            chart_count: Some(count),
            ..LevelCount::default()
        })
        .collect()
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
    use grooverr_proto::v1::{StepsType, release::Type as ReleaseType};

    use super::*;

    fn pack(site: &str, id: u64, name: &str, count: Option<i32>) -> Release {
        Release {
            path: Some(format!("sites/{site}/releases/pack-{id}")),
            display_name: Some(name.to_owned()),
            r#type: Some(ReleaseType::PACK.into()),
            song_count: count,
            size_bytes: Some(1000),
            ..Release::default()
        }
    }

    fn site_pack(id: &str, name: &str, song_count: i32, plays: i32) -> SitePack {
        SitePack {
            id: id.to_owned(),
            publication: Publication {
                display_name: Some(name.to_owned()),
                song_count: Some(song_count),
                etterna_online_play_count: Some(plays),
                ..Publication::default()
            },
            ..SitePack::default()
        }
    }

    fn site(_site: &str, releases: Vec<Release>) -> SavedSite {
        SavedSite {
            releases,
            ..SavedSite::default()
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
                "sites/stepmania-online/releases/pack-1",
                "sites/etterna-online/releases/pack-2",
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
                    &sha256(b"sites/one/releases/pack-2")[..6]
                )
                .as_str()
            )
        );
        assert_eq!(publications[1].song_count, Some(5));
        assert_eq!(
            publications[1].releases,
            ["sites/one/releases/pack-2", "sites/two/releases/pack-9",]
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
        let levels = vec![LevelCount {
            steps_type: Some(StepsType::DANCE_DOUBLE.into()),
            level: Some(9),
            chart_count: Some(3),
            ..LevelCount::default()
        }];
        let mut one_site = site("one", vec![one]);
        one_site.packs = vec![SitePack {
            id: "1".to_owned(),
            publication: Publication {
                display_name: Some("Pack".to_owned()),
                song_count: Some(9),
                levels: levels.clone(),
                ..Publication::default()
            },
            ..SitePack::default()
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
    }

    #[test]
    fn a_number_goes_to_the_release_of_its_site_else_to_the_name() {
        let twice = [1, 2].map(|id| pack("one", id, "Twice", Some(5)));
        let mut one = site("one", twice.to_vec());
        one.path = "sites/one".to_owned();
        one.packs = vec![
            site_pack("2", "Twice", 5, 20),
            site_pack("1", "Twice", 5, 10),
        ];
        let mut two = site("two", Vec::new());
        two.path = "sites/two".to_owned();
        two.packs = vec![
            site_pack("7", "Named", 5, 0),
            site_pack("8", "Nobody offers it", 5, 1),
        ];
        let three = site("three", vec![pack("three", 3, "Named!", None)]);
        let joined = join_with(&[one, two, three], &Sheet::default(), &HashMap::new());
        let found = joined
            .iter()
            .map(|joined| {
                let (site, id) = &joined.site_packs[0];
                let publication = &joined.publication;
                (&**site, &**id, publication.etterna_online_play_count)
            })
            .collect::<Vec<_>>();
        assert_eq!(
            found,
            [
                ("sites/one", "1", Some(10)),
                ("sites/one", "2", Some(20)),
                ("sites/two", "7", Some(0)),
            ]
        );
        assert_eq!(joined[2].publication.song_count, Some(5));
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
    fn releases_with_a_file_come_first_and_the_first_gives_the_size() {
        let mut with_file = pack("one", 1, "Pack", Some(1));
        with_file.path = Some("sites/one/releases/pack-1".to_owned());
        let mut without = pack("two", 2, "Pack", Some(1));
        without.size_bytes = None;
        let mut larger = pack("three", 3, "Pack", Some(1));
        larger.size_bytes = Some(2000);
        let sites = [
            site("two", vec![without]),
            site("one", vec![with_file]),
            site("three", vec![larger]),
        ];
        let publications = join(&sites);
        assert_eq!(
            publications[0].releases,
            [
                "sites/one/releases/pack-1",
                "sites/three/releases/pack-3",
                "sites/two/releases/pack-2",
            ]
        );
        assert_eq!(publications[0].size_bytes, Some(1000));
        // Nobody says it, and that is not zero.
        assert_eq!(join(&sites[..1])[0].size_bytes, None);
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
    fn packs_and_numbers_choose_by_exact_name_then_count() {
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
        three.packs = vec![
            site_pack("1", "In The Groove Rebirth +", 5, 100),
            site_pack("2", "In The Groove Rebirth", 4, 200),
        ];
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
            ["sites/one/releases/pack-1", "sites/two/releases/pack-4",]
        );
        assert_eq!(base.etterna_online_play_count, Some(200));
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
            ["sites/one/releases/pack-2", "sites/two/releases/pack-3",]
        );
        assert_eq!(plus.etterna_online_play_count, Some(100));
    }
}
