//! The settings that are needed to start (ADR-0018). All else is a resource of the API.

use std::{
    env,
    ffi::OsString,
    net::{Ipv4Addr, SocketAddr},
    path::PathBuf,
    time::Duration,
};

use anyhow::{Context, Result};
use grooverr_indexers::BaseUrls;

/// The number comes from the name, see ADR-0018.
const DEFAULT_PORT: u16 = 9481;
/// A shared group can write, as the arr apps advise.
const DEFAULT_UMASK: u32 = 0o002;
const DEFAULT_SITE_CACHE_HOURS: u64 = 24;

/// Where Grooverr listens, and the folders that it uses.
#[derive(Debug, Clone)]
pub struct Config {
    /// Where the server listens. Port 0 takes any that is free.
    pub address: SocketAddr,
    /// The database and its copies.
    pub config_dir: PathBuf,
    /// The library.
    pub packs_dir: PathBuf,
    /// The courses.
    pub courses_dir: PathBuf,
    /// The same folder as the games see it, each on its own machine. DeadSync keeps the score of a course under it.
    pub game_courses_dirs: Vec<String>,
    /// The playlists for everybody.
    pub playlists_dir: PathBuf,
    /// The profiles of the players.
    pub profiles_dir: PathBuf,
    /// What others may not do with new files.
    pub umask: u32,
    /// How long a folder must be quiet after a change, before it is read.
    pub quiet_time: Duration,
    /// How often the folders of the players, playlists and courses are read.
    pub small_folders_every: Duration,
    /// How long a worker waits after a panic. Tests set it to almost nothing.
    pub restart_after: Duration,
    /// The addresses of the indexer sites.
    pub indexer_sites: BaseUrls,
    /// The time after which an indexer site gets one more request.
    pub indexer_delay: Duration,
    /// How long an indexer waits after its first failure.
    pub indexer_backoff: Duration,
    /// The longest that an indexer waits after failures.
    pub indexer_retry_cap: Duration,
    /// How long the answer of a site is good.
    pub site_cache: Duration,
    /// If the site workers read the full lists in the background.
    pub catalogue: bool,
    /// How long the catalogue worker pauses after each join.
    pub join_pause: Duration,
}

impl Config {
    /// Reads the environment variables.
    ///
    /// # Errors
    ///
    /// If one has a value that cannot be, or nothing says where the folders are.
    pub fn from_env() -> Result<Self> {
        let folders = Folders::find(|variable| env::var_os(variable))?;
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
        let data = |variable, name| {
            env::var_os(variable).map_or_else(|| folders.data.join(name), PathBuf::from)
        };
        Ok(Self {
            address: (Ipv4Addr::UNSPECIFIED, port).into(),
            courses_dir: data("GROOVERR_COURSES_DIR", "courses"),
            game_courses_dirs: game_folders(
                env::var("GROOVERR_GAME_COURSES_DIRS").ok().as_deref(),
            )?,
            playlists_dir: data("GROOVERR_PLAYLISTS_DIR", "playlists"),
            profiles_dir: data("GROOVERR_PROFILES_DIR", "profiles"),
            packs_dir: data("GROOVERR_PACKS_DIR", "packs"),
            config_dir: folders.config,
            umask,
            quiet_time: Duration::from_secs(10),
            small_folders_every: Duration::from_secs(30),
            restart_after: Duration::from_mins(1),
            indexer_sites: grooverr_indexers::base_urls(),
            indexer_delay: Duration::from_secs(2),
            indexer_backoff: Duration::from_mins(1),
            indexer_retry_cap: Duration::from_hours(24),
            site_cache: site_cache(env::var("GROOVERR_SITE_CACHE_HOURS").ok().as_deref())?,
            catalogue: catalogue(env::var("GROOVERR_CATALOGUE").ok().as_deref())?,
            join_pause: Duration::from_secs(10),
        })
    }
}

/// A month at most, because an answer is not kept for longer.
fn site_cache(hours: Option<&str>) -> Result<Duration> {
    let hours = hours.map_or(Some(DEFAULT_SITE_CACHE_HOURS), |hours| hours.parse().ok());
    let hours = hours.filter(|hours| (1..=720).contains(hours));
    let hours = hours.context("GROOVERR_SITE_CACHE_HOURS must be a whole number from 1 to 720")?;
    Ok(Duration::from_hours(hours))
}

/// Full paths of Linux, macOS or Windows, because the game can run on another system.
fn game_folders(folders: Option<&str>) -> Result<Vec<String>> {
    let folders = folders.unwrap_or_default().split(';').map(str::trim);
    let folders = folders.filter(|folder| !folder.is_empty());
    let full = |folder: &str| {
        let drive = folder
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphabetic);
        folder.starts_with('/')
            || folder.starts_with(r"\\")
            || drive && folder[1..].starts_with(r":\")
    };
    let mut found = Vec::new();
    for folder in folders {
        if !full(folder) {
            anyhow::bail!(
                "GROOVERR_GAME_COURSES_DIRS must have full paths with `;` between them, and `{folder}` is not one"
            );
        }
        found.push(folder.to_owned());
    }
    Ok(found)
}

/// If the sites are read in the background.
fn catalogue(value: Option<&str>) -> Result<bool> {
    match value {
        None | Some("on") => Ok(true),
        Some("off") => Ok(false),
        Some(_) => anyhow::bail!("GROOVERR_CATALOGUE must be `on` or `off`"),
    }
}

/// The two folders that have all others, if no variable moves them.
#[derive(Debug, PartialEq)]
struct Folders {
    config: PathBuf,
    data: PathBuf,
}

impl Folders {
    /// Our own variable comes first, then what systemd gives to a service, then the standard folder of the user.
    fn find(variable: impl Fn(&str) -> Option<OsString>) -> Result<Self> {
        let folder = |name| variable(name).map(PathBuf::from);
        let of_user = |name, in_home| {
            // The standard says to ignore one that is not a full path.
            let folder = folder(name).filter(|folder| folder.is_absolute());
            let folder = folder.or_else(|| Some(PathBuf::from(variable("HOME")?).join(in_home)));
            Some(folder?.join("grooverr"))
        };
        let of_service = folder("STATE_DIRECTORY");
        let config = folder("GROOVERR_CONFIG_DIR")
            .or_else(|| of_service.clone())
            .or_else(|| of_user("XDG_STATE_HOME", ".local/state"))
            .context("set GROOVERR_CONFIG_DIR to a folder for the database")?;
        let data = folder("GROOVERR_DATA_DIR")
            .or_else(|| Some(of_service?.join("data")))
            .or_else(|| of_user("XDG_DATA_HOME", ".local/share"))
            .context("set GROOVERR_DATA_DIR to a folder for the packs and all else")?;
        Ok(Self { config, data })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(variables: &[(&str, &str)]) -> Option<(String, String)> {
        let folders = Folders::find(|name| {
            let found = variables.iter().find(|(variable, _)| *variable == name);
            found.map(|(_, value)| value.into())
        });
        let folders = folders.ok()?;
        let text = |folder: PathBuf| folder.to_str().unwrap().to_owned();
        Some((text(folders.config), text(folders.data)))
    }

    #[test]
    fn the_answer_of_a_site_is_good_for_a_day_or_as_long_as_the_setting_says() {
        let hours = |hours| site_cache(hours).ok().map(|time| time.as_secs() / 3600);
        assert_eq!(hours(None), Some(24));
        assert_eq!(hours(Some("1")), Some(1));
        assert_eq!(hours(Some("720")), Some(720));
        for wrong in ["", "0", "721", "-1", "1.5", "day"] {
            assert_eq!(hours(Some(wrong)), None, "{wrong}");
        }
    }

    #[test]
    fn the_folders_of_the_games_are_full_paths_of_any_system() {
        let folders = |text: Option<&str>| game_folders(text).ok();
        assert_eq!(folders(None), Some(vec![]));
        assert_eq!(folders(Some("")), Some(vec![]));
        let two = [
            "/home/ann/.local/share/deadsync/courses",
            r"C:\Games\DeadSync\courses",
        ];
        assert_eq!(
            folders(Some(&two.join("; "))),
            Some(two.map(str::to_owned).to_vec())
        );
        for wrong in ["courses", "~/courses", "/a;courses", "C:courses", "é"] {
            assert_eq!(folders(Some(wrong)), None, "{wrong}");
        }
    }

    #[test]
    fn folders_come_from_the_setting_then_systemd_then_the_user() {
        let folders = |config: &str, data: &str| Some((config.to_owned(), data.to_owned()));
        let home = ("HOME", "/home/ann");
        let user = folders(
            "/home/ann/.local/state/grooverr",
            "/home/ann/.local/share/grooverr",
        );
        assert_eq!(find(&[home]), user);
        assert_eq!(find(&[home, ("XDG_STATE_HOME", "state")]), user);
        let moved = [
            home,
            ("XDG_STATE_HOME", "/state"),
            ("XDG_DATA_HOME", "/share"),
        ];
        assert_eq!(find(&moved), folders("/state/grooverr", "/share/grooverr"));
        let service = ("STATE_DIRECTORY", "/var/lib/grooverr");
        let of_service = folders("/var/lib/grooverr", "/var/lib/grooverr/data");
        assert_eq!(find(&[home, service]), of_service);
        let data = ("GROOVERR_DATA_DIR", "/srv/dance");
        assert_eq!(
            find(&[home, service, data]),
            folders("/var/lib/grooverr", "/srv/dance")
        );
        assert_eq!(find(&[data]), None);
    }
}
