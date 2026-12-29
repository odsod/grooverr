//! The settings that are needed to start (ADR-0018). All else is a resource of the API.

use std::{
    env,
    net::{Ipv4Addr, SocketAddr},
    path::PathBuf,
    time::Duration,
};

use anyhow::{Context, Result};
use grooverr_indexers::Sites;

/// The number comes from the name, see ADR-0018.
const DEFAULT_PORT: u16 = 9481;
/// A shared group can write, as the arr apps advise.
const DEFAULT_UMASK: u32 = 0o002;

/// Where grooverr listens, and the folders that it uses.
#[derive(Debug, Clone)]
pub struct Config {
    /// Where the server listens. Port 0 takes any that is free.
    pub address: SocketAddr,
    /// The database and its copies.
    pub config_dir: PathBuf,
    /// The first library.
    pub packs_dir: PathBuf,
    /// The projections.
    pub projections_dir: PathBuf,
    /// The courses.
    pub courses_dir: PathBuf,
    /// The playlists for everybody.
    pub playlists_dir: PathBuf,
    /// The profiles of the players.
    pub profiles_dir: PathBuf,
    /// What others may not do with new files.
    pub umask: u32,
    /// How long a library must be quiet after a change, before it is read.
    pub quiet_time: Duration,
    /// How often the folders of the players, playlists and courses are read.
    pub small_folders_every: Duration,
    /// How long a worker waits after a panic. Tests set it to almost nothing.
    pub restart_after: Duration,
    /// How long a projection tries again by itself after an error that can pass. The first time is after a small part of it.
    pub retry_for: Duration,
    /// The addresses of the indexer sites.
    pub indexer_sites: Sites,
    /// How long between two requests to one indexer site.
    pub indexer_delay: Duration,
    /// How long an indexer waits after its first failure.
    pub indexer_backoff: Duration,
    /// The longest that an indexer waits after failures.
    pub indexer_retry_cap: Duration,
}

impl Config {
    /// Reads the environment variables.
    ///
    /// # Errors
    ///
    /// If one has a value that cannot be.
    pub fn from_env() -> Result<Self> {
        let port = match env::var("GROOVERR_PORT") {
            Ok(port) => port
                .parse()
                .context("GROOVERR_PORT must be a port, such as 9481")?,
            Err(_) => DEFAULT_PORT,
        };
        let umask = match env::var("GROOVERR_UMASK") {
            Ok(umask) => u32::from_str_radix(&umask, 8)
                .context("GROOVERR_UMASK must be octal, such as 002")?,
            Err(_) => DEFAULT_UMASK,
        };
        let data = folder("GROOVERR_DATA_DIR").unwrap_or_else(|| PathBuf::from("/data"));
        let data = |variable, name| folder(variable).unwrap_or_else(|| data.join(name));
        Ok(Self {
            address: (Ipv4Addr::UNSPECIFIED, port).into(),
            config_dir: folder("GROOVERR_CONFIG_DIR").unwrap_or_else(|| PathBuf::from("/config")),
            projections_dir: data("GROOVERR_PROJECTIONS_DIR", "projections"),
            courses_dir: data("GROOVERR_COURSES_DIR", "courses"),
            playlists_dir: data("GROOVERR_PLAYLISTS_DIR", "playlists"),
            profiles_dir: data("GROOVERR_PROFILES_DIR", "profiles"),
            packs_dir: folder("GROOVERR_DATA_DIR")
                .unwrap_or_else(|| PathBuf::from("/data"))
                .join("packs"),
            umask,
            quiet_time: Duration::from_secs(10),
            small_folders_every: Duration::from_secs(30),
            restart_after: Duration::from_mins(1),
            retry_for: Duration::from_mins(5),
            indexer_sites: grooverr_indexers::sites(),
            indexer_delay: Duration::from_secs(2),
            indexer_backoff: Duration::from_mins(1),
            indexer_retry_cap: Duration::from_hours(24),
        })
    }
}

fn folder(variable: &str) -> Option<PathBuf> {
    env::var_os(variable).map(PathBuf::from)
}
