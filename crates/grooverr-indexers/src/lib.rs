//! The websites that have songs, and how to ask them.

mod arrowcloud;
mod etterna_online;
mod itgcontent;
mod itgdb;
mod link;
mod pack_archive;
pub mod packs_sheet;
mod reenigne;
mod simfile_archive;
mod stepmania_online;
mod zenius_i_vanisher;

use std::{
    collections::HashMap,
    io::{Read, Seek, SeekFrom},
    num::NonZeroU32,
    sync::Arc,
    time::{Duration, SystemTime},
};

use buffa_types::google::protobuf::Timestamp;
use bytes::Bytes;
use governor::{DefaultKeyedRateLimiter, Quota};
use grooverr_proto::v1::{Ranking, RankingEntry, Release, publication::Level};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use scraper::{ElementRef, Selector};
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex as AsyncMutex;

use pack_archive::PackEnd;

pub use arrowcloud::{Hashes, PlayCount, Plays};

/// How much of the packs of a site Grooverr can list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Packs {
    /// The site has only rankings.
    None,
    /// Its full list of packs can be read in the background.
    All,
}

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
    /// If it can use the cookie of a login.
    pub accepts_cookie: bool,
    /// What packs it offers.
    pub packs: Packs,
    /// If it has rankings.
    pub has_rankings: bool,
    /// If it has an archive for each song, as Zenius-I-vanisher does.
    pub song_archives: bool,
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
}

impl From<Vec<Release>> for PackList {
    fn from(releases: Vec<Release>) -> Self {
        Self {
            releases,
            tags: HashMap::new(),
        }
    }
}

/// All rankings of one site, with their entries.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RankingList {
    /// The ranking.
    pub ranking: Ranking,
    /// Its entries, in the order of the site.
    pub entries: Vec<RankingEntry>,
    /// Levels of packs, by the path of their entry. Only some sites give them.
    #[serde(default)]
    pub levels: HashMap<String, Vec<Level>>,
    /// Where to get each song, by the path of its entry. Only some sites give them.
    #[serde(default)]
    pub releases: HashMap<String, Vec<String>>,
    /// The date on which each pack last changed, by its ID. Only some sites give them.
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub pack_updates: HashMap<String, String>,
}

/// All indexers that this version of Grooverr has.
pub const INDEXERS: &[Info] = &[
    Info {
        id: stepmania_online::ID,
        display_name: "StepManiaOnline",
        site_url: "https://stepmaniaonline.net/",
        base_url: "https://stepmaniaonline.net/",
        accepts_cookie: false,
        packs: Packs::All,
        has_rankings: false,
        song_archives: false,
    },
    Info {
        id: zenius_i_vanisher::ID,
        display_name: "Zenius-I-vanisher",
        site_url: "https://zenius-i-vanisher.com/",
        base_url: "https://zenius-i-vanisher.com/v5.2/",
        accepts_cookie: false,
        packs: Packs::All,
        has_rankings: true,
        song_archives: true,
    },
    Info {
        id: arrowcloud::ID,
        display_name: "ArrowCloud",
        site_url: "https://arrowcloud.dance/",
        base_url: "https://api.arrowcloud.dance/",
        accepts_cookie: false,
        packs: Packs::None,
        has_rankings: true,
        song_archives: false,
    },
    Info {
        id: itgcontent::ID,
        display_name: "itgcontent.net",
        site_url: "https://itgcontent.net/",
        base_url: "https://itgcontent.net/",
        accepts_cookie: false,
        packs: Packs::None,
        has_rankings: true,
        song_archives: false,
    },
    Info {
        id: etterna_online::ID,
        display_name: "Etterna Online",
        site_url: "https://etternaonline.com/",
        base_url: "https://api.etternaonline.com/",
        accepts_cookie: false,
        packs: Packs::All,
        has_rankings: true,
        song_archives: false,
    },
    Info {
        id: itgdb::ID,
        display_name: "ITGdb",
        site_url: "https://itgdb.net/",
        base_url: "https://itgdb.net/",
        accepts_cookie: false,
        packs: Packs::All,
        has_rankings: false,
        song_archives: false,
    },
    Info {
        id: reenigne::ID,
        display_name: "reenigne mirror",
        site_url: "http://mirror.reenigne.net/simfiles/",
        base_url: "http://mirror.reenigne.net/simfiles/",
        accepts_cookie: false,
        packs: Packs::All,
        has_rankings: false,
        song_archives: false,
    },
    Info {
        id: simfile_archive::ID,
        display_name: "Simfile Archive",
        site_url: "https://simfilearchive.dev/",
        base_url: "https://simfilearchive.dev/",
        accepts_cookie: false,
        packs: Packs::All,
        has_rankings: false,
        song_archives: false,
    },
];

/// Find the information of an indexer by its ID.
#[must_use]
pub fn info(id: &str) -> Option<&'static Info> {
    INDEXERS.iter().find(|info| info.id == id)
}

/// The address of each site, by the ID of its indexer. Tests point them at a fake site.
pub type Sites = HashMap<&'static str, String>;

/// The real addresses.
#[must_use]
pub fn sites() -> Sites {
    let mut sites = INDEXERS
        .iter()
        .map(|info| (info.id, info.base_url.to_owned()))
        .collect::<Sites>();
    sites.insert(packs_sheet::ID, packs_sheet::BASE_URL.to_owned());
    sites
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
    /// The site needs a login cookie.
    NeedsCookie,
    /// The site changed, and its answer cannot be read.
    Changed(String),
    /// The site no longer has this release.
    NotFound,
    /// The site has no pack archive for this category.
    NoArchive,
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
            Source::Response(response) => response.chunk().await.map_err(|error| Failure::Down {
                retry_after: None,
                message: format!("The site stopped sending the file: {error}."),
            }),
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

/// How many requests one site gets at once.
const BURST: u32 = 5;

/// Reads the title in a simfile. It gets the bytes, and `sm` or `ssc`. Only `grooverr-deadsync` reads simfiles (ADR-0007).
pub type ReadTitle = fn(&[u8], &str) -> Option<String>;

/// The HTTP client for the sites. A clone shares the limiter.
#[derive(Debug, Clone)]
pub struct Client {
    http: reqwest::Client,
    sites: Sites,
    read_title: ReadTitle,
    /// The requests that each site can make now.
    limiter: Arc<DefaultKeyedRateLimiter<String>>,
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
    pub fn new(
        http: reqwest::Client,
        sites: Sites,
        delay: Duration,
        read_title: ReadTitle,
    ) -> Self {
        let quota = Quota::with_period(delay)
            .expect("the delay between requests to a site must not be zero")
            .allow_burst(NonZeroU32::new(BURST).expect("the burst must not be zero"));
        Self {
            http,
            sites,
            read_title,
            limiter: Arc::new(DefaultKeyedRateLimiter::keyed(quota)),
            pack_ends: Arc::new(AsyncMutex::new(Vec::new())),
        }
    }

    /// Searches one indexer.
    ///
    /// # Errors
    ///
    /// If the site does not answer, changes, or asks for a login.
    pub async fn list(
        &self,
        id: &str,
        want: Want<'_>,
        cookie: Option<&str>,
    ) -> Result<PackList, Failure> {
        let base = self.sites.get(id).ok_or(Failure::NotFound)?;
        match id {
            stepmania_online::ID => stepmania_online::list(self, base, want, cookie)
                .await
                .map(PackList::from),
            zenius_i_vanisher::ID => zenius_i_vanisher::list(self, base, want, cookie)
                .await
                .map(PackList::from),
            etterna_online::ID => etterna_online::list(self, base, want, cookie)
                .await
                .map(PackList::from),
            itgdb::ID => itgdb::list(self, base, want, cookie).await,
            reenigne::ID => reenigne::list(self, base, want, cookie)
                .await
                .map(PackList::from),
            simfile_archive::ID => simfile_archive::list(self, base, want, cookie)
                .await
                .map(PackList::from),
            _ => Err(Failure::NotFound),
        }
    }

    /// Searches `StepManiaOnline` for the names of the packs where a credit is this name.
    ///
    /// # Errors
    ///
    /// If the site does not answer, or its answer cannot be read.
    pub async fn credit(
        &self,
        id: &str,
        name: &str,
        cookie: Option<&str>,
    ) -> Result<Vec<String>, Failure> {
        let base = self.sites.get(id).ok_or(Failure::NotFound)?;
        match id {
            stepmania_online::ID => stepmania_online::credit(self, base, name, cookie).await,
            _ => Err(Failure::NotFound),
        }
    }

    /// Counts the recent plays of the charts in one pack of `ArrowCloud`.
    ///
    /// # Errors
    ///
    /// If the site does not answer or its answer cannot be read.
    pub async fn plays(&self, id: &str, pack_id: &str, since: Timestamp) -> Result<Plays, Failure> {
        let base = self.sites.get(id).ok_or(Failure::NotFound)?;
        match id {
            arrowcloud::ID => arrowcloud::plays(self, base, pack_id, since).await,
            _ => Err(Failure::NotFound),
        }
    }

    /// Reads the chart hashes of one pack of `ArrowCloud`.
    ///
    /// # Errors
    ///
    /// If the site does not answer or its answer cannot be read.
    pub async fn hashes(&self, id: &str, pack_id: &str) -> Result<Vec<String>, Failure> {
        let base = self.sites.get(id).ok_or(Failure::NotFound)?;
        match id {
            arrowcloud::ID => arrowcloud::hashes(self, base, pack_id).await,
            _ => Err(Failure::NotFound),
        }
    }

    /// Gets one release from one indexer.
    ///
    /// # Errors
    ///
    /// If the site does not answer, changes, asks for a login, or no longer has it.
    pub async fn get(
        &self,
        id: &str,
        release_id: &str,
        cookie: Option<&str>,
    ) -> Result<Release, Failure> {
        let base = self.sites.get(id).ok_or(Failure::NotFound)?;
        match id {
            stepmania_online::ID => stepmania_online::get(self, base, release_id, cookie).await,
            zenius_i_vanisher::ID => zenius_i_vanisher::get(self, base, release_id, cookie).await,
            etterna_online::ID => etterna_online::get(self, base, release_id, cookie).await,
            itgdb::ID => itgdb::get(self, base, release_id, cookie).await,
            reenigne::ID => reenigne::get(self, base, release_id, cookie).await,
            simfile_archive::ID => simfile_archive::get(self, base, release_id, cookie).await,
            _ => Err(Failure::NotFound),
        }
    }

    /// Asks one indexer if it works.
    ///
    /// # Errors
    ///
    /// If the site does not answer or its answer cannot be read.
    pub async fn test(&self, id: &str, cookie: Option<&str>) -> Result<(), Failure> {
        let base = self.sites.get(id).ok_or(Failure::NotFound)?;
        match id {
            stepmania_online::ID => stepmania_online::test(self, base, cookie).await,
            zenius_i_vanisher::ID => zenius_i_vanisher::test(self, base, cookie).await,
            arrowcloud::ID => arrowcloud::test(self, base, cookie).await,
            itgcontent::ID => itgcontent::test(self, base, cookie).await,
            etterna_online::ID => etterna_online::test(self, base, cookie).await,
            itgdb::ID => itgdb::test(self, base, cookie).await,
            reenigne::ID => reenigne::test(self, base, cookie).await,
            simfile_archive::ID => simfile_archive::test(self, base, cookie).await,
            _ => Err(Failure::NotFound),
        }
    }

    /// Gets all rankings of one site, with their entries.
    ///
    /// # Errors
    ///
    /// If the site does not answer, changes, or asks for a login.
    pub async fn rankings(
        &self,
        id: &str,
        cookie: Option<&str>,
    ) -> Result<Vec<RankingList>, Failure> {
        let base = self.sites.get(id).ok_or(Failure::NotFound)?;
        match id {
            arrowcloud::ID => arrowcloud::rankings(self, base, cookie).await,
            zenius_i_vanisher::ID => zenius_i_vanisher::rankings(self, base, cookie).await,
            itgcontent::ID => itgcontent::rankings(self, base, cookie).await,
            etterna_online::ID => etterna_online::rankings(self, base, cookie).await,
            _ => Err(Failure::NotFound),
        }
    }

    /// Starts the download of one release.
    ///
    /// # Errors
    ///
    /// If the site does not answer, changes, asks for a login, or no longer has it.
    pub async fn download(
        &self,
        release: &Release,
        cookie: Option<&str>,
    ) -> Result<Download, Failure> {
        let path = release.path.as_deref().ok_or(Failure::NotFound)?;
        let rest = path.strip_prefix("indexers/").ok_or(Failure::NotFound)?;
        let (id, _) = rest.split_once("/releases/").ok_or(Failure::NotFound)?;
        let info = info(id).ok_or(Failure::NotFound)?;
        let base = self.sites.get(info.id).ok_or(Failure::NotFound)?;
        match info.id {
            stepmania_online::ID => stepmania_online::download(self, base, release, cookie).await,
            zenius_i_vanisher::ID => zenius_i_vanisher::download(self, base, release).await,
            etterna_online::ID => etterna_online::download(self, base, release, cookie).await,
            itgdb::ID => itgdb::download(self, base, release, cookie).await,
            reenigne::ID => reenigne::download(self, release).await,
            simfile_archive::ID => simfile_archive::download(self, release).await,
            _ => Err(Failure::NotFound),
        }
    }

    /// Starts the download of a link (ADR-0036).
    ///
    /// # Errors
    ///
    /// If the link is not supported, its host does not answer, or it gives no file.
    pub async fn download_url(&self, url: &str) -> Result<Download, Failure> {
        let response = self.file(url, None).await?;
        Ok(Download::from(response))
    }

    /// The direct address of a file for a link (ADR-0036).
    pub(crate) fn resolve_link(&self, link: &str) -> Result<String, Failure> {
        link::resolve(link, &self.sites)
    }

    /// The titles of the songs of one pack, from its indexer.
    pub(crate) async fn pack_titles(
        &self,
        id: &str,
        pack_release_id: &str,
        cookie: Option<&str>,
    ) -> Result<Vec<String>, Failure> {
        Ok(self
            .list(id, Want::Pack(pack_release_id), cookie)
            .await?
            .releases
            .into_iter()
            .filter_map(|release| release.display_name)
            .collect())
    }

    async fn pack_end(&self, url: &str) -> Result<PackEnd, Failure> {
        let mut ends = self.pack_ends.lock().await;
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
        self.pack_ends.lock().await.retain(|end| end.url != url);
    }

    async fn wait_for_request(&self, url: &str) {
        self.limiter.until_key_ready(&authority(url)).await;
    }

    async fn get_url(
        &self,
        url: &str,
        cookie: Option<&str>,
        allow_not_found: bool,
        range: Option<&str>,
    ) -> Result<reqwest::Response, Failure> {
        self.wait_for_request(url).await;
        let mut request = self.http.get(url);
        if let Some(cookie) = cookie {
            request = request.header(reqwest::header::COOKIE, cookie);
        }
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
        cookie: Option<&str>,
        allow_not_found: bool,
        range: Option<&str>,
    ) -> Result<reqwest::Response, Failure> {
        let url = format!("{}{}", base.trim_end_matches('/'), path);
        self.get_url(&url, cookie, allow_not_found, range).await
    }

    async fn file(&self, link: &str, range: Option<&str>) -> Result<reqwest::Response, Failure> {
        let host = reqwest::Url::parse(link)
            .ok()
            .and_then(|url| url.host_str().map(ToOwned::to_owned))
            .unwrap_or_else(|| link.to_owned());
        let url = link::resolve(link, &self.sites)?;
        let response = self
            .get_url(&url, None, false, range)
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

    async fn post_form(
        &self,
        base: &str,
        path: &str,
        fields: &[(&str, String)],
        cookie: Option<&str>,
        max: usize,
    ) -> Result<String, Failure> {
        let url = format!("{}{}", base.trim_end_matches('/'), path);
        let body = fields
            .iter()
            .map(|(name, value)| format!("{}={}", percent_encode(name), percent_encode(value)))
            .collect::<Vec<_>>()
            .join("&");
        self.wait_for_request(&url).await;
        let mut request = self
            .http
            .post(&url)
            .header(
                reqwest::header::CONTENT_TYPE,
                "application/x-www-form-urlencoded",
            )
            .body(body);
        if let Some(cookie) = cookie {
            request = request.header(reqwest::header::COOKIE, cookie);
        }
        let response = self.send_response(request, false).await?;
        read_text(response, max).await
    }

    async fn send_response(
        &self,
        request: reqwest::RequestBuilder,
        allow_not_found: bool,
    ) -> Result<reqwest::Response, Failure> {
        let response = request.send().await.map_err(|error| Failure::Down {
            retry_after: None,
            message: format!("The site did not answer: {error}."),
        })?;
        let status = response.status();
        if status.is_success() {
            return Ok(response);
        }
        if allow_not_found && status.as_u16() == 404 {
            return Err(Failure::NotFound);
        }
        if matches!(status.as_u16(), 401 | 403) {
            return Err(Failure::NeedsCookie);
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

    async fn get_text(
        &self,
        base: &str,
        path: &str,
        cookie: Option<&str>,
        max: usize,
    ) -> Result<String, Failure> {
        let response = self.get_response(base, path, cookie, false, None).await?;
        read_text(response, max).await
    }
}

fn file_failure(failure: Failure, host: &str) -> Failure {
    match failure {
        Failure::Down { message, .. } => Failure::HostDown(message),
        Failure::NotFound | Failure::NeedsCookie | Failure::Changed(_) => {
            link::unsupported(format!("The link on `{host}` did not give a file."))
        }
        Failure::HostDown(_)
        | Failure::UnsupportedLink(_)
        | Failure::NotInArchive(_)
        | Failure::NoArchive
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
    let bytes = response.bytes().await.map_err(|error| Failure::Down {
        retry_after: None,
        message: format!("The site stopped sending its answer: {error}."),
    })?;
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
    let (_, id) = release.path.as_deref()?.rsplit_once("/releases/")?;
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

pub(crate) fn parse_timestamp(text: &str) -> Option<Timestamp> {
    timestamp(text.parse::<jiff::Timestamp>().ok()?)
}

pub(crate) fn timestamp_from_millis(millis: i64) -> Option<Timestamp> {
    timestamp(jiff::Timestamp::from_millisecond(millis).ok()?)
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
