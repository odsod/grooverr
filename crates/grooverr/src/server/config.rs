//! The settings that are needed to start (ADR-0018). All else is a resource of the API.

use std::{
    env,
    ffi::OsString,
    net::{Ipv4Addr, SocketAddr},
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::{Context, Result};
use grooverr_sites::BaseUrls;

use crate::server::mounts::Mounts;

/// The number comes from the name, see ADR-0018.
const DEFAULT_PORT: u16 = 9481;
/// A shared group can write, as the arr apps advise.
const DEFAULT_UMASK: u32 = 0o002;
/// How long the answer of a site is good.
const SITE_CACHE: Duration = Duration::from_hours(24);
/// Where games keep their data if they do not follow the standard of Linux.
pub const GAMES_IN_HOME: &[&str] = &[".itgmania", ".stepmania-5.1", ".project-outfox"];

/// Where Grooverr listens, and the folders that it uses.
#[derive(Debug, Clone)]
pub struct Config {
    /// Where the server listens. Port 0 takes any that is free.
    pub address: SocketAddr,
    /// The database and its copies.
    pub config_dir: PathBuf,
    /// What can be made again, such as the previews.
    pub cache_dir: PathBuf,
    /// All that Grooverr can see: each song folder and game is in one of these.
    pub data_dirs: Vec<PathBuf>,
    /// Where Grooverr makes folders of its own, such as the first one for songs.
    pub own_dir: PathBuf,
    /// What is lost with the container.
    pub mounts: Mounts,
    /// What others may not do with new files.
    pub umask: u32,
    /// How long a folder must be quiet after a change, before it is read.
    pub quiet_time: Duration,
    /// How often the files of the games are read.
    pub small_folders_every: Duration,
    /// How long a worker waits after a panic. Tests set it to almost nothing.
    pub restart_after: Duration,
    /// The addresses of the sites.
    pub site_urls: BaseUrls,
    /// The time after which a site gets one more request.
    pub site_delay: Duration,
    /// How long a site waits after its first failure.
    pub site_backoff: Duration,
    /// The longest that a site waits after failures.
    pub site_retry_cap: Duration,
    /// How long the answer of a site is good. Only tests change it.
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
        let folders = Folders::find(|variable| env::var_os(variable), Path::is_dir)?;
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
        Ok(Self {
            address: (Ipv4Addr::UNSPECIFIED, port).into(),
            config_dir: folders.config,
            cache_dir: folders.cache,
            mounts: Mounts::read(),
            data_dirs: folders.data,
            own_dir: folders.own,
            umask,
            quiet_time: Duration::from_secs(10),
            small_folders_every: Duration::from_secs(30),
            restart_after: Duration::from_mins(1),
            site_urls: grooverr_sites::base_urls(),
            site_delay: Duration::from_secs(2),
            site_backoff: Duration::from_mins(1),
            site_retry_cap: Duration::from_hours(24),
            site_cache: SITE_CACHE,
            catalogue: catalogue(env::var("GROOVERR_CATALOGUE").ok().as_deref())?,
            join_pause: Duration::from_secs(10),
        })
    }
}

/// If the sites are read in the background.
fn catalogue(value: Option<&str>) -> Result<bool> {
    match value {
        None | Some("on") => Ok(true),
        Some("off") => Ok(false),
        Some(_) => anyhow::bail!("GROOVERR_CATALOGUE must be `on` or `off`"),
    }
}

/// Where all is, if no variable moves it.
#[derive(Debug, PartialEq)]
struct Folders {
    config: PathBuf,
    cache: PathBuf,
    data: Vec<PathBuf>,
    own: PathBuf,
}

impl Folders {
    /// Our own variable comes first, then what systemd gives to a service, then the standard folders of the user.
    fn find(
        variable: impl Fn(&str) -> Option<OsString>,
        is_dir: impl Fn(&Path) -> bool,
    ) -> Result<Self> {
        let folder = |name| variable(name).map(PathBuf::from);
        let home = || folder("HOME");
        let of_user = |name, in_home| {
            // The standard says to ignore one that is not a full path.
            let folder = folder(name).filter(|folder| folder.is_absolute());
            folder.or_else(|| Some(home()?.join(in_home)))
        };
        let of_service = folder("STATE_DIRECTORY");
        let config = folder("GROOVERR_CONFIG_DIR")
            .or_else(|| of_service.clone())
            .or_else(|| Some(of_user("XDG_STATE_HOME", ".local/state")?.join("grooverr")))
            .context("set GROOVERR_CONFIG_DIR to a folder for the database")?;
        let cache = folder("GROOVERR_CONFIG_DIR").map(|config| config.join("cache"));
        let cache = cache
            .or_else(|| folder("CACHE_DIRECTORY"))
            .or_else(|| Some(of_user("XDG_CACHE_HOME", ".cache")?.join("grooverr")))
            .unwrap_or_else(|| config.join("cache"));
        let only_ours = folder("GROOVERR_DATA_DIR").or_else(|| Some(of_service?.join("data")));
        if let Some(data) = only_ours {
            return Ok(Self {
                config,
                cache,
                own: data.clone(),
                data: vec![data],
            });
        }
        let data = of_user("XDG_DATA_HOME", ".local/share")
            .context("set GROOVERR_DATA_DIR to the folder that has the games and the songs")?;
        let own = data.join("grooverr");
        let games = home().into_iter().flat_map(|home| {
            let games = GAMES_IN_HOME.iter();
            games.map(move |game| home.join(game))
        });
        let data = [data].into_iter().chain(games.filter(|game| is_dir(game)));
        Ok(Self {
            config,
            cache,
            data: data.collect(),
            own,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The folder for the database, those of the games, and the one for what Grooverr makes.
    fn find(variables: &[(&str, &str)], there: &[&str]) -> Option<[String; 3]> {
        let variable = |name: &str| {
            let found = variables.iter().find(|(variable, _)| *variable == name);
            found.map(|(_, value)| value.into())
        };
        let is_dir = |folder: &Path| there.iter().any(|there| folder == Path::new(there));
        let folders = Folders::find(variable, is_dir).ok()?;
        let text = |folder: &PathBuf| folder.to_str().unwrap().to_owned();
        let data = folders.data.iter().map(text).collect::<Vec<_>>();
        Some([text(&folders.config), data.join(" "), text(&folders.own)])
    }

    #[test]
    fn the_cache_follows_the_database_or_the_standard() {
        let cache = |variables: &[(&str, &str)]| {
            let variable = |name: &str| {
                let found = variables.iter().find(|(variable, _)| *variable == name);
                found.map(|(_, value)| value.into())
            };
            let folders = Folders::find(variable, |_| false).unwrap();
            folders.cache.to_str().unwrap().to_owned()
        };
        let home = ("HOME", "/home/ann");
        assert_eq!(cache(&[home]), "/home/ann/.cache/grooverr");
        assert_eq!(
            cache(&[home, ("XDG_CACHE_HOME", "/cache")]),
            "/cache/grooverr"
        );
        let service = ("STATE_DIRECTORY", "/var/lib/grooverr");
        let of_service = ("CACHE_DIRECTORY", "/var/cache/grooverr");
        assert_eq!(cache(&[home, service, of_service]), "/var/cache/grooverr");
        assert_eq!(cache(&[service]), "/var/lib/grooverr/cache");
        let image = [
            ("GROOVERR_CONFIG_DIR", "/config"),
            ("GROOVERR_DATA_DIR", "/data"),
        ];
        assert_eq!(cache(&image), "/config/cache");
    }

    #[test]
    fn folders_come_from_the_setting_then_systemd_then_the_user() {
        let folders = |all: [&str; 3]| Some(all.map(str::to_owned));
        let home = ("HOME", "/home/ann");
        let user = folders([
            "/home/ann/.local/state/grooverr",
            "/home/ann/.local/share",
            "/home/ann/.local/share/grooverr",
        ]);
        assert_eq!(find(&[home], &[]), user);
        assert_eq!(find(&[home, ("XDG_STATE_HOME", "state")], &[]), user);
        let moved = [
            home,
            ("XDG_STATE_HOME", "/state"),
            ("XDG_DATA_HOME", "/share"),
        ];
        let expected = folders([
            "/state/grooverr",
            "/share /home/ann/.itgmania",
            "/share/grooverr",
        ]);
        assert_eq!(find(&moved, &["/home/ann/.itgmania"]), expected);
        let service = ("STATE_DIRECTORY", "/var/lib/grooverr");
        let data = "/var/lib/grooverr/data";
        let of_service = folders(["/var/lib/grooverr", data, data]);
        assert_eq!(find(&[home, service], &["/home/ann/.itgmania"]), of_service);
        let data = ("GROOVERR_DATA_DIR", "/srv/dance");
        assert_eq!(
            find(&[home, service, data], &[]),
            folders(["/var/lib/grooverr", "/srv/dance", "/srv/dance"])
        );
        assert_eq!(find(&[data], &[]), None);
    }
}
