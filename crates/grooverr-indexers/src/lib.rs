//! The websites that have songs, and how to ask them.

mod stepmania_online;

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use bytes::Bytes;
use grooverr_proto::v1::Release;
use tokio::sync::Mutex;

/// What grooverr knows about one indexer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Info {
    /// The ID in the path of the indexer.
    pub id: &'static str,
    /// The name of the site.
    pub display_name: &'static str,
    /// The address of the site.
    pub site_url: &'static str,
    /// If it can use the cookie of a login.
    pub accepts_cookie: bool,
}

/// All indexers that this version of grooverr has.
pub const INDEXERS: [Info; 1] = [Info {
    id: "stepmania-online",
    display_name: "StepManiaOnline",
    site_url: "https://stepmaniaonline.net/",
    accepts_cookie: false,
}];

/// Find the information of an indexer by its ID.
#[must_use]
pub fn info(id: &str) -> Option<&'static Info> {
    INDEXERS.iter().find(|info| info.id == id)
}

/// The addresses of the sites. Tests point them at a fake site.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sites {
    /// The address of `StepManiaOnline`.
    pub stepmania_online: String,
}

impl Default for Sites {
    fn default() -> Self {
        Self {
            stepmania_online: INDEXERS[0].site_url.to_owned(),
        }
    }
}

impl Sites {
    fn base(&self, id: &str) -> Option<&str> {
        match id {
            "stepmania-online" => Some(&self.stepmania_online),
            _ => None,
        }
    }
}

/// What a search asks an indexer for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Want<'a> {
    /// The newest packs.
    Newest,
    /// Packs that match these words.
    Search(&'a str),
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
}

/// A download from a site, as a stream of chunks.
#[derive(Debug)]
pub struct Download {
    response: reqwest::Response,
}

impl From<reqwest::Response> for Download {
    fn from(response: reqwest::Response) -> Self {
        Self { response }
    }
}

impl Download {
    /// The length that the site said it sends, if it said.
    #[must_use]
    pub fn size(&self) -> Option<u64> {
        self.response.content_length()
    }

    /// The next chunk, or `None` at the end.
    ///
    /// # Errors
    ///
    /// `SITE_DOWN` if the connection stops before the file is complete.
    pub async fn chunk(&mut self) -> Result<Option<Bytes>, Failure> {
        self.response.chunk().await.map_err(|error| Failure::Down {
            retry_after: None,
            message: format!("The site stopped sending the file: {error}."),
        })
    }
}

/// The HTTP client for the sites. A clone is the same pace.
#[derive(Debug, Clone)]
pub struct Client {
    http: reqwest::Client,
    sites: Sites,
    delay: Duration,
    pace: Arc<Mutex<Option<Instant>>>,
}

impl Client {
    /// Makes a client that waits `delay` between requests to one site.
    #[must_use]
    pub fn new(sites: Sites, delay: Duration) -> Self {
        let http = match reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(30))
            .build()
        {
            Ok(http) => http,
            Err(_) => reqwest::Client::new(),
        };
        Self {
            http,
            sites,
            delay,
            pace: Arc::new(Mutex::new(None)),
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
    ) -> Result<Vec<Release>, Failure> {
        let base = self.sites.base(id).ok_or(Failure::NotFound)?;
        match id {
            "stepmania-online" => stepmania_online::list(self, base, want, cookie).await,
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
        let base = self.sites.base(id).ok_or(Failure::NotFound)?;
        match id {
            "stepmania-online" => stepmania_online::get(self, base, release_id, cookie).await,
            _ => Err(Failure::NotFound),
        }
    }

    /// Asks one indexer if it works.
    ///
    /// # Errors
    ///
    /// If the site does not answer or its answer cannot be read.
    pub async fn test(&self, id: &str, cookie: Option<&str>) -> Result<(), Failure> {
        let base = self.sites.base(id).ok_or(Failure::NotFound)?;
        match id {
            "stepmania-online" => stepmania_online::test(self, base, cookie).await,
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
        id: &str,
        release_id: &str,
        cookie: Option<&str>,
    ) -> Result<Download, Failure> {
        let base = self.sites.base(id).ok_or(Failure::NotFound)?;
        match id {
            "stepmania-online" => stepmania_online::download(self, base, release_id, cookie).await,
            _ => Err(Failure::NotFound),
        }
    }

    async fn wait_turn(&self) {
        let mut last = self.pace.lock().await;
        if let Some(last) = *last {
            let elapsed = last.elapsed();
            if let Some(wait) = self.delay.checked_sub(elapsed) {
                tokio::time::sleep(wait).await;
            }
        }
        *last = Some(Instant::now());
    }

    async fn get_response(
        &self,
        base: &str,
        path: &str,
        cookie: Option<&str>,
        allow_not_found: bool,
    ) -> Result<reqwest::Response, Failure> {
        let url = format!("{}{}", base.trim_end_matches('/'), path);
        self.wait_turn().await;
        let mut request = self.http.get(&url);
        if let Some(cookie) = cookie {
            request = request.header(reqwest::header::COOKIE, cookie);
        }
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
        let response = self.get_response(base, path, cookie, false).await?;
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
}
