//! The websites that have songs, and how to ask them.

mod arrowcloud;
mod ddrpad;
mod etterna_online;
mod itg_packs;
mod itgcontent;
mod itgdb;
mod link;
mod pack_archive;
mod reenigne;
mod simfile_archive;
mod stepmania_online;

use std::{
    collections::HashMap,
    fmt::Display,
    io::{Read, Seek, SeekFrom},
    num::NonZeroU32,
    sync::{Arc, Mutex as StdMutex},
    time::{Duration, SystemTime},
};

use async_trait::async_trait;
use buffa_types::google::protobuf::Timestamp;
use bytes::Bytes;
use governor::{DefaultKeyedRateLimiter, Quota};
pub use grooverr_proto::v1::indexer::Provides;
use grooverr_proto::v1::{IndexerPlayer, LevelCount, Play, Publication, Release, StepArtist};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use scraper::{ElementRef, Selector};
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex as AsyncMutex;

use pack_archive::PackEnd;

pub use arrowcloud::{Chart, ChartSong, PackCharts, PlayCount, Plays};
pub use itg_packs::{QUERY as SHEET_QUERY, Sheet, SheetEvent, SheetPack, is_nobody, split_names};

/// What Grooverr knows about one indexer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Info {
    /// The ID in the path of the indexer.
    pub id: &'static str,
    /// The name of the site.
    pub display_name: &'static str,
    /// The address of the site, for a person.
    pub site_url: &'static str,
    /// The base address for requests, which can have a path.
    pub base_url: &'static str,
    /// What the site gives.
    pub provides: &'static [Provides],
}

impl Info {
    /// The path of the indexer.
    #[must_use]
    pub fn path(&self) -> String {
        format!("{PATH}{}", self.id)
    }

    /// If this site gives this kind of thing.
    #[must_use]
    pub fn gives(&self, provides: Provides) -> bool {
        self.provides.contains(&provides)
    }
}

/// One site. What it does not give, it leaves out.
#[async_trait]
pub trait SiteReader: Send + Sync {
    /// What this site is and gives.
    fn info(&self) -> &'static Info;
    /// Asks if the site works.
    async fn test(&self) -> Result<(), Failure>;
    /// Lists releases for a search.
    async fn list(&self, _want: Want<'_>) -> Result<PackList, Failure> {
        Err(Failure::NotFound)
    }
    /// Gets one release.
    async fn get(&self, _release_id: &str) -> Result<Release, Failure> {
        Err(Failure::NotFound)
    }
    /// Starts a download of one release.
    async fn download(&self, _release: &Release) -> Result<Download, Failure> {
        Err(Failure::NotFound)
    }
    /// Reads the songs and charts of one pack.
    async fn charts(&self, _pack_id: &str) -> Result<Vec<ChartSong>, Failure> {
        Err(Failure::NotFound)
    }
    /// Counts the recent plays of one pack. `expected` is about how many there are, so that no more is read than that.
    async fn plays(
        &self,
        _pack_id: &str,
        _since: Timestamp,
        _expected: i32,
    ) -> Result<Plays, Failure> {
        Err(Failure::NotFound)
    }
    /// Finds the packs of one step artist.
    async fn credit(&self, _name: &str) -> Result<Vec<String>, Failure> {
        Err(Failure::NotFound)
    }
    /// Finds players by a part of their name.
    async fn find_players(&self, _name: &str) -> Result<Vec<IndexerPlayer>, Failure> {
        Err(Failure::NotFound)
    }
    /// Reads a player and a page of their plays, the last received first. The first page is 1.
    async fn player_plays(&self, _player_id: &str, _page: i32) -> Result<PlayerPlays, Failure> {
        Err(Failure::NotFound)
    }
    /// Reads the spreadsheet of events, tags and step artists.
    async fn sheet(&self) -> Result<Sheet, Failure> {
        Err(Failure::NotFound)
    }
}

/// A player of a site, and a page of their plays.
#[derive(Debug, Clone)]
pub struct PlayerPlays {
    /// What the site says of the player.
    pub player: IndexerPlayer,
    /// The plays of the page, the last received first.
    pub plays: Vec<RecordedPlay>,
    /// If there is a page after this one.
    pub has_next_page: bool,
}

/// A play that a site recorded.
#[derive(Debug, Clone)]
pub struct RecordedPlay {
    /// Its ID at the site.
    pub id: String,
    /// The hash of the chart.
    pub hash: String,
    /// The artist of the song. Not set if the site does not say.
    pub artist: Option<String>,
    /// All else that the site says. It has no path, because it belongs to no player here.
    pub play: Play,
}

/// The HTTP client for one site.
#[derive(Debug)]
pub(crate) struct Http {
    client: Client,
    base: String,
}

/// Makes one site from its client.
pub(crate) type MakeReader = fn(Http) -> Box<dyn SiteReader>;

/// What a site is, and how it is made.
pub(crate) static SITES: &[(&Info, MakeReader)] = &[
    (&stepmania_online::INFO, stepmania_online::new),
    (&arrowcloud::INFO, arrowcloud::new),
    (&itgcontent::INFO, itgcontent::new),
    (&etterna_online::INFO, etterna_online::new),
    (&itgdb::INFO, itgdb::new),
    (&reenigne::INFO, reenigne::new),
    (&simfile_archive::INFO, simfile_archive::new),
    (&itg_packs::INFO, itg_packs::new),
    (&ddrpad::INFO, ddrpad::new),
];

/// All indexers that this version of Grooverr has.
pub fn indexers() -> impl Iterator<Item = &'static Info> {
    SITES.iter().map(|(info, _)| *info)
}

/// The indexers that give this kind of thing.
pub fn indexers_that(gives: Provides) -> impl Iterator<Item = &'static Info> {
    indexers().filter(move |info| info.gives(gives))
}

/// What all paths of indexers start with.
const PATH: &str = "indexers/";

/// Finds what this version knows about the indexer with this path.
#[must_use]
pub fn info(path: &str) -> Option<&'static Info> {
    let id = path.strip_prefix(PATH)?;
    indexers().find(|info| info.id == id)
}

/// The path of a release, from the ID of its indexer and its own.
pub(crate) fn release_path(indexer: &str, id: impl Display) -> String {
    format!("{PATH}{indexer}/releases/{id}")
}

/// The path of a player of a site, from the ID of the indexer and their own.
pub(crate) fn player_path(indexer: &str, id: impl Display) -> String {
    format!("{PATH}{indexer}/players/{id}")
}

/// The path of the indexer of a release, and the ID of the release there.
#[must_use]
pub fn split_release(path: &str) -> Option<(&str, &str)> {
    path.split_once("/releases/")
}

/// What a site's list of packs gives, with tags outside the API of `Release`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PackList {
    /// The releases of the list.
    #[serde(default)]
    pub releases: Vec<Release>,
    /// Tags of packs, by the path of their release.
    #[serde(default)]
    pub tags: HashMap<String, Vec<String>>,
    /// Levels of one pack, from its page. Only some sites give them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub levels: Vec<LevelCount>,
    /// What the site knows of packs, also of those that it does not offer. Only in the list of all packs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub packs: Vec<SitePack>,
    /// What the site knows of step artists. Only in the list of all packs.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub step_artists: Vec<StepArtist>,
}

/// What a site knows of one pack.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SitePack {
    /// Its ID at the site, such as `304`. If the site offers it, its release has the ID `pack-304`.
    pub id: String,
    /// When it last changed. Only some sites give it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
    /// Only what the site says: its name, and such as its numbers.
    pub publication: Publication,
}

impl From<Vec<Release>> for PackList {
    fn from(releases: Vec<Release>) -> Self {
        Self {
            releases,
            ..Self::default()
        }
    }
}

/// The address of each site, by the ID of its indexer. Tests point them at a fake site.
pub type BaseUrls = HashMap<&'static str, String>;

/// The real addresses.
#[must_use]
pub fn base_urls() -> BaseUrls {
    indexers()
        .map(|info| (info.id, info.base_url.to_owned()))
        .collect()
}

/// What a search asks an indexer for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Want<'a> {
    /// The newest packs.
    Newest,
    /// Packs that match these words.
    Search(&'a str),
    /// The songs of one pack, by its release ID.
    Pack(&'a str),
    /// All packs of a site that has releases.
    AllPacks,
}

/// Why a call to a site failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// The site did not answer, does not work, or asks to wait.
    Down {
        /// How long the site asks us to wait, from `Retry-After`.
        retry_after: Option<Duration>,
        /// A sentence for a person.
        message: String,
    },
    /// The site refuses programs for now.
    Blocked,
    /// The site changed, and its answer cannot be read.
    Changed(String),
    /// The site no longer has this release.
    NotFound,
    /// The song is not a single folder in the archive of its pack.
    NotInArchive(String),
    /// A host of a file did not answer, or refused the file for now.
    HostDown(String),
    /// The link has no file, its host is not supported, or it gave a web page.
    UnsupportedLink(String),
    /// A file of Grooverr could not be used.
    Storage(String),
}

/// A download from a site, as a stream of chunks.
#[derive(Debug)]
pub struct Download {
    source: Source,
    size: Option<u64>,
}

#[derive(Debug)]
enum Source {
    Response(reqwest::Response),
    File(std::fs::File),
}

impl From<reqwest::Response> for Download {
    fn from(response: reqwest::Response) -> Self {
        let size = response.content_length();
        Self {
            source: Source::Response(response),
            size,
        }
    }
}

impl Download {
    pub(crate) fn file(mut file: std::fs::File) -> Result<Self, Failure> {
        let size = file
            .metadata()
            .map_err(|error| temporary_file(&error))
            .map(|metadata| metadata.len())?;
        file.seek(SeekFrom::Start(0))
            .map_err(|error| temporary_file(&error))?;
        Ok(Self {
            source: Source::File(file),
            size: Some(size),
        })
    }

    /// The length that the site said it sends, if it said.
    #[must_use]
    pub fn size(&self) -> Option<u64> {
        self.size
    }

    /// The next chunk, or `None` at the end.
    ///
    /// # Errors
    ///
    /// `SITE_DOWN` if the connection stops before the file is complete.
    pub async fn chunk(&mut self) -> Result<Option<Bytes>, Failure> {
        match &mut self.source {
            Source::Response(response) => response
                .chunk()
                .await
                .map_err(|error| stopped(&error, "The site stopped sending the file.")),
            Source::File(file) => {
                let mut buffer = vec![0_u8; 64 * 1024];
                let read = file
                    .read(&mut buffer)
                    .map_err(|error| temporary_file(&error))?;
                if read == 0 {
                    return Ok(None);
                }
                buffer.truncate(read);
                Ok(Some(Bytes::from(buffer)))
            }
        }
    }
}

pub(crate) fn temporary_file(error: &std::io::Error) -> Failure {
    Failure::Storage(format!("Grooverr could not use a temporary file: {error}."))
}

tokio::task_local! {
    static SITE_WORKER: bool;
}

/// Runs a future as a site worker, whose requests yield to those of a person.
pub async fn site_worker<F: std::future::Future>(future: F) -> F::Output {
    SITE_WORKER.scope(true, future).await
}

fn is_site_worker() -> bool {
    SITE_WORKER.try_with(|worker| *worker).unwrap_or(false)
}

/// How many requests one site gets at once.
const BURST: u32 = 5;

/// How often a site worker looks whether a person waits.
const TURN: Duration = Duration::from_millis(100);

/// Reads the title in a simfile. It gets the bytes, and `sm` or `ssc`. Only `grooverr-deadsync` reads simfiles (ADR-0007).
pub type ReadTitle = fn(&[u8], &str) -> Option<String>;

/// The HTTP client for the sites. A clone shares the limiter.
#[derive(Debug, Clone)]
struct Client {
    http: reqwest::Client,
    sites: BaseUrls,
    read_title: ReadTitle,
    /// The requests that each site can make now.
    limiter: Arc<DefaultKeyedRateLimiter<String>>,
    /// One `Arc<()>` for each host. Each person who waits holds a clone.
    people: Arc<StdMutex<HashMap<String, Arc<()>>>>,
    /// The ends of the last pack archives that a song was read from.
    pack_ends: Arc<AsyncMutex<Vec<PackEnd>>>,
}

impl Client {
    /// Makes a client that lets one site have `BURST` requests at once, then one more after `delay`.
    ///
    /// # Panics
    ///
    /// If `delay` is zero.
    #[must_use]
    fn new(http: reqwest::Client, sites: BaseUrls, delay: Duration, read_title: ReadTitle) -> Self {
        let quota = Quota::with_period(delay)
            .expect("the delay between requests to a site must not be zero")
            .allow_burst(NonZeroU32::new(BURST).expect("the burst must not be zero"));
        Self {
            http,
            sites,
            read_title,
            limiter: Arc::new(DefaultKeyedRateLimiter::keyed(quota)),
            people: Arc::new(StdMutex::new(HashMap::new())),
            pack_ends: Arc::new(AsyncMutex::new(Vec::new())),
        }
    }

    fn people(&self, key: &str) -> Arc<()> {
        let mut people = self
            .people
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Arc::clone(people.entry(key.to_owned()).or_default())
    }

    async fn wait_for_request(&self, url: &str) {
        let key = authority(url);
        if is_site_worker() {
            loop {
                let free = {
                    let people = self.people(&key);
                    Arc::strong_count(&people) <= 2
                };
                if free && self.limiter.check_key(&key).is_ok() {
                    return;
                }
                tokio::time::sleep(TURN).await;
            }
        }
        let _people = self.people(&key);
        self.limiter.until_key_ready(&key).await;
    }

    async fn get_url(
        &self,
        url: &str,
        allow_not_found: bool,
        range: Option<&str>,
    ) -> Result<reqwest::Response, Failure> {
        self.wait_for_request(url).await;
        let mut request = self.http.get(url);
        if let Some(range) = range {
            request = request.header(reqwest::header::RANGE, range);
        }
        let response = self.send_response(request, allow_not_found).await?;
        if range.is_some() && response.status().as_u16() != 206 {
            return Err(Failure::NotInArchive(
                "The site does not send parts of the archive.".to_owned(),
            ));
        }
        Ok(response)
    }

    async fn get_response(
        &self,
        base: &str,
        path: &str,
        allow_not_found: bool,
        range: Option<&str>,
    ) -> Result<reqwest::Response, Failure> {
        let url = format!("{}{}", base.trim_end_matches('/'), path);
        self.get_url(&url, allow_not_found, range).await
    }

    async fn file(&self, link: &str, range: Option<&str>) -> Result<reqwest::Response, Failure> {
        let host = reqwest::Url::parse(link)
            .ok()
            .and_then(|url| url.host_str().map(ToOwned::to_owned))
            .unwrap_or_else(|| link.to_owned());
        let url = link::resolve(link, &self.sites)?;
        let response = self
            .get_url(&url, false, range)
            .await
            .map_err(|failure| file_failure(failure, &host))?;
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default();
        if content_type
            .trim_start()
            .to_ascii_lowercase()
            .starts_with("text/html")
        {
            return Err(link::unsupported(format!(
                "The link on `{host}` gave a web page instead of an archive."
            )));
        }
        Ok(response)
    }

    async fn send_response(
        &self,
        request: reqwest::RequestBuilder,
        allow_not_found: bool,
    ) -> Result<reqwest::Response, Failure> {
        let response = request
            .send()
            .await
            .map_err(|error| stopped(&error, "The site did not answer."))?;
        let status = response.status();
        if status.is_success() {
            return Ok(response);
        }
        if allow_not_found && status.as_u16() == 404 {
            return Err(Failure::NotFound);
        }
        if matches!(status.as_u16(), 401 | 403) {
            return Err(Failure::Blocked);
        }
        let retry_after = response
            .headers()
            .get(reqwest::header::RETRY_AFTER)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.trim().parse::<u64>().ok())
            .map(Duration::from_secs);
        let code = status.as_u16();
        if code == 429 || status.is_server_error() {
            return Err(Failure::Down {
                retry_after,
                message: format!("The site answered with status {code}."),
            });
        }
        Err(Failure::Changed(format!(
            "The site answered with status {code}."
        )))
    }

    async fn get_text(&self, base: &str, path: &str, max: usize) -> Result<String, Failure> {
        let response = self.get_response(base, path, false, None).await?;
        read_text(response, max).await
    }

    async fn download_url(&self, url: &str) -> Result<Download, Failure> {
        let response = self.file(url, None).await?;
        Ok(Download::from(response))
    }
}

/// All sites, and the client that reaches them.
pub struct SiteReaders {
    client: Client,
    sites: Vec<Box<dyn SiteReader>>,
}

impl std::fmt::Debug for SiteReaders {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SiteReaders")
            .field("client", &self.client)
            .field(
                "sites",
                &self
                    .sites
                    .iter()
                    .map(|site| site.info().id)
                    .collect::<Vec<_>>(),
            )
            .finish()
    }
}

impl SiteReaders {
    /// Makes the sites, and a client that lets one site have `BURST` requests at once, then one more after `delay`.
    ///
    /// # Panics
    ///
    /// If `delay` is zero.
    #[must_use]
    pub fn new(
        http: reqwest::Client,
        sites: BaseUrls,
        delay: Duration,
        read_title: ReadTitle,
    ) -> Self {
        let client = Client::new(http, sites, delay, read_title);
        let sites = SITES
            .iter()
            .filter_map(|(info, make)| {
                let base = client.sites.get(info.id)?.clone();
                let http = Http {
                    client: client.clone(),
                    base,
                };
                Some(make(http))
            })
            .collect();
        Self { client, sites }
    }

    /// Finds a site by its ID.
    ///
    /// # Errors
    ///
    /// `NOT_FOUND` if this version has no such site.
    pub fn site(&self, id: &str) -> Result<&dyn SiteReader, Failure> {
        self.sites
            .iter()
            .find(|site| site.info().id == id)
            .map(AsRef::as_ref)
            .ok_or(Failure::NotFound)
    }

    /// Starts the download of a link (ADR-0036).
    ///
    /// # Errors
    ///
    /// If the link is not supported, its host does not answer, or it gives no file.
    pub async fn download_url(&self, url: &str) -> Result<Download, Failure> {
        self.client.download_url(url).await
    }
}

impl Http {
    pub(crate) fn base(&self) -> &str {
        &self.base
    }

    pub(crate) fn page_url(&self, path: &str) -> String {
        page_url(&self.base, path)
    }

    pub(crate) async fn get_text(&self, path: &str, max: usize) -> Result<String, Failure> {
        self.client.get_text(&self.base, path, max).await
    }

    pub(crate) async fn get_response(
        &self,
        path: &str,
        allow_not_found: bool,
        range: Option<&str>,
    ) -> Result<reqwest::Response, Failure> {
        self.client
            .get_response(&self.base, path, allow_not_found, range)
            .await
    }

    pub(crate) async fn download_url(&self, url: &str) -> Result<Download, Failure> {
        self.client.download_url(url).await
    }

    pub(crate) fn resolve_link(&self, link: &str) -> Result<String, Failure> {
        link::resolve(link, &self.client.sites)
    }

    pub(crate) async fn file(
        &self,
        url: &str,
        range: Option<&str>,
    ) -> Result<reqwest::Response, Failure> {
        self.client.file(url, range).await
    }

    pub(crate) fn read_title(&self, bytes: &[u8], extension: &str) -> Option<String> {
        (self.client.read_title)(bytes, extension)
    }

    async fn pack_end(&self, url: &str) -> Result<PackEnd, Failure> {
        let mut ends = self.client.pack_ends.lock().await;
        if let Some(end) = ends.iter().find(|end| end.url == url) {
            return Ok(end.clone());
        }
        let end = pack_archive::fetch_pack_end(self, url).await?;
        ends.push(end.clone());
        if ends.len() > 4 {
            ends.remove(0);
        }
        Ok(end)
    }

    async fn forget_pack_end(&self, url: &str) {
        self.client
            .pack_ends
            .lock()
            .await
            .retain(|end| end.url != url);
    }

    /// Makes the archive of one song from the parts of its pack.
    pub(crate) async fn song_archive(
        &self,
        indexer: &dyn SiteReader,
        pack_release_id: &str,
        url: &str,
        title: &str,
    ) -> Result<Download, Failure> {
        let file = pack_archive::song_archive(self, indexer, pack_release_id, url, title).await?;
        Download::file(file)
    }
}

/// The cause goes to the log, because it helps nobody on a page.
fn stopped(error: &reqwest::Error, message: &str) -> Failure {
    tracing::info!(%error, "{message}");
    Failure::Down {
        retry_after: None,
        message: message.to_owned(),
    }
}

fn file_failure(failure: Failure, host: &str) -> Failure {
    match failure {
        Failure::Down { message, .. } => Failure::HostDown(message),
        Failure::NotFound | Failure::Blocked | Failure::Changed(_) => {
            link::unsupported(format!("The link on `{host}` did not give a file."))
        }
        Failure::HostDown(_)
        | Failure::UnsupportedLink(_)
        | Failure::NotInArchive(_)
        | Failure::Storage(_) => failure,
    }
}

fn authority(url: &str) -> String {
    let Ok(parsed) = reqwest::Url::parse(url) else {
        return url.to_owned();
    };
    let host = parsed.host_str().unwrap_or_default();
    match parsed.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_owned(),
    }
}

async fn read_text(response: reqwest::Response, max: usize) -> Result<String, Failure> {
    if response
        .content_length()
        .is_some_and(|size| size > max as u64)
    {
        return Err(Failure::Changed(format!(
            "The answer from the site is larger than {max} bytes."
        )));
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|error| stopped(&error, "The site stopped sending its answer."))?;
    if bytes.len() > max {
        return Err(Failure::Changed(format!(
            "The answer from the site is larger than {max} bytes."
        )));
    }
    String::from_utf8(bytes.to_vec()).map_err(|error| {
        Failure::Changed(format!(
            "The answer from the site is not text in UTF-8: {error}."
        ))
    })
}

pub(crate) fn pack_id_of(release_id: &str) -> Option<u64> {
    release_id.strip_prefix("pack-")?.parse().ok()
}

pub(crate) fn song_id_of(release_id: &str) -> Option<u64> {
    release_id.strip_prefix("song-")?.parse().ok()
}

pub(crate) fn song_ref(release_id: &str) -> Option<(u64, u64)> {
    let rest = release_id.strip_prefix("song-")?;
    let (pack_id, song_id) = rest.split_once('-')?;
    Some((pack_id.parse().ok()?, song_id.parse().ok()?))
}

pub(crate) fn selector(value: &str) -> Selector {
    Selector::parse(value).expect("the selector is valid")
}

pub(crate) fn href<'a>(element: &ElementRef<'a>) -> &'a str {
    element.value().attr("href").unwrap_or_default()
}

pub(crate) fn id_after(value: &str, marker: &str) -> Option<u64> {
    let rest = &value[value.find(marker)? + marker.len()..];
    let digits = rest
        .chars()
        .take_while(char::is_ascii_digit)
        .collect::<String>();
    digits.parse().ok()
}

pub(crate) fn element_text(element: &ElementRef<'_>) -> String {
    element
        .text()
        .collect::<Vec<_>>()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub(crate) fn page_url(base: &str, path: &str) -> String {
    format!("{}{}", base.trim_end_matches('/'), path)
}

/// The numbers in a text.
pub(crate) fn numbers(text: &str) -> Vec<&str> {
    text.split(|character: char| !(character.is_ascii_digit() || character == '.'))
        .filter(|part| !part.is_empty())
        .collect()
}

/// Reads a number that is zero or more, and rounds it.
pub(crate) fn rounded(text: &str) -> Option<i32> {
    let value = text.trim().parse::<f64>().ok()?;
    if !value.is_finite() || value < 0.0 {
        return None;
    }
    value.round().to_string().parse().ok()
}

/// Reads a tempo, such as `150-190` or `131`, as the lowest and highest.
pub(crate) fn parse_bpm(text: &str) -> Option<(f64, f64)> {
    let mut values = numbers(text).into_iter();
    let first = values.next()?.parse::<f64>().ok()?;
    let last = values.next().map_or(Ok(first), str::parse::<f64>).ok()?;
    if !first.is_finite() || !last.is_finite() || first < 0.0 || last < 0.0 {
        return None;
    }
    Some((first.min(last), first.max(last)))
}

/// Fills the lowest and highest level from the steps when the site gave only those.
pub(crate) fn fill_levels(release: &mut Release) {
    if release.min_level.is_some() || release.max_level.is_some() {
        return;
    }
    let mut levels = release.steps.iter().filter_map(|step| step.level);
    let Some(first) = levels.next() else {
        return;
    };
    let (min, max) = levels.fold((first, first), |(min, max), level| {
        (min.min(level), max.max(level))
    });
    release.min_level = Some(min);
    release.max_level = Some(max);
}

pub(crate) fn release_id(release: &Release) -> Option<&str> {
    let (_, id) = split_release(release.path.as_deref()?)?;
    Some(id)
}

pub(crate) fn parse_json<'a, T: Deserialize<'a>>(text: &'a str, site: &str) -> Result<T, Failure> {
    serde_json::from_str(text)
        .map_err(|error| Failure::Changed(format!("The answer of {site} cannot be read: {error}.")))
}

pub(crate) fn timestamp(time: jiff::Timestamp) -> Option<Timestamp> {
    let time = SystemTime::try_from(time).ok()?;
    Some(time.into())
}

pub(crate) fn number<T: TryInto<i32>>(value: T) -> i32 {
    value.try_into().unwrap_or(i32::MAX)
}

/// If a name has each of the words, without capitals and accents.
pub(crate) fn name_matches(name: &str, words: &str) -> bool {
    let name = grooverr_core::text::fold(name);
    words
        .split_whitespace()
        .all(|word| name.contains(&grooverr_core::text::fold(word)))
}

pub(crate) fn percent_encode(value: &str) -> String {
    const ENCODED: &AsciiSet = &NON_ALPHANUMERIC
        .remove(b'-')
        .remove(b'_')
        .remove(b'.')
        .remove(b'~');
    utf8_percent_encode(value, ENCODED).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_person_does_not_wait_for_a_site_worker() {
        use std::{
            sync::{Arc, Mutex},
            time::Instant,
        };
        use tokio::{
            io::{AsyncReadExt, AsyncWriteExt},
            net::TcpListener,
        };

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let asked = Arc::new(Mutex::new(Vec::<String>::new()));
        let recorded = Arc::clone(&asked);
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let recorded = Arc::clone(&recorded);
                tokio::spawn(async move {
                    let mut buffer = [0_u8; 2048];
                    let read = stream.read(&mut buffer).await.unwrap_or(0);
                    let head = String::from_utf8_lossy(&buffer[..read]);
                    let path = head
                        .lines()
                        .next()
                        .and_then(|line| line.split_whitespace().nth(1))
                        .unwrap_or_default()
                        .to_owned();
                    recorded.lock().unwrap().push(path.clone());
                    let body = if path.starts_with("/api/search") {
                        r#"{"results":[]}"#
                    } else {
                        "ID, Pack Name, Song Count, Size, Sync, PackType, Substyle, Min Version\n1, \"Pack\", 1, 1, null, pad, technical, Stepmania 5\n"
                    };
                    let response = format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(),
                        body
                    );
                    let _ = stream.write_all(response.as_bytes()).await;
                });
            }
        });
        let indexers = Arc::new(SiteReaders::new(
            reqwest::Client::new(),
            [("stepmania-online", format!("http://{address}"))].into(),
            Duration::from_millis(300),
            |_, _| None,
        ));
        let background = {
            let indexers = Arc::clone(&indexers);
            tokio::spawn(async move {
                let site = indexers.site("stepmania-online").unwrap();
                site_worker(async {
                    for _ in 0..8 {
                        site.test().await.unwrap();
                    }
                })
                .await;
            })
        };
        loop {
            if asked.lock().unwrap().len() >= 5 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
        let start = Instant::now();
        indexers
            .site("stepmania-online")
            .unwrap()
            .credit("x")
            .await
            .unwrap();
        assert!(
            start.elapsed() < Duration::from_millis(500),
            "the person waited too long: {:?}",
            start.elapsed()
        );
        background.await.unwrap();
        let paths = asked.lock().unwrap().clone();
        let search = paths
            .iter()
            .position(|path| path.starts_with("/api/search"))
            .unwrap();
        assert_eq!(search, 5, "the person gets the next turn: {paths:?}");
    }

    #[test]
    fn indexers_say_what_they_give() {
        let stepmania_online = info("indexers/stepmania-online").unwrap();
        assert_eq!(
            stepmania_online.provides,
            [Provides::RELEASES, Provides::STEP_ARTISTS]
        );
        let arrowcloud = info("indexers/arrowcloud").unwrap();
        assert_eq!(
            arrowcloud.provides,
            [
                Provides::LEVELS,
                Provides::PLAY_COUNTS,
                Provides::CHARTS,
                Provides::PLAYERS
            ]
        );
        let itg_packs = info("indexers/itg-packs").unwrap();
        assert_eq!(
            itg_packs.provides,
            [Provides::TAGS, Provides::EVENTS, Provides::STEP_ARTISTS,]
        );
        let charts = indexers_that(Provides::CHARTS)
            .map(|info| info.id)
            .collect::<Vec<_>>();
        assert_eq!(charts, ["arrowcloud"]);
        let releases = indexers_that(Provides::RELEASES)
            .map(|info| info.id)
            .collect::<Vec<_>>();
        assert!(releases.contains(&"stepmania-online"));
        assert!(!releases.contains(&"arrowcloud"));
    }
}
