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
    /// All that Grooverr can see: each song folder and game is in one of these.
    pub data_dirs: Vec<PathBuf>,
    /// Where Grooverr makes folders of its own, such as the first one for songs.
    pub own_dir: PathBuf,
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
        let data = |variable, name| {
            env::var_os(variable).map_or_else(|| folders.own.join(name), PathBuf::from)
        };
        Ok(Self {
            address: (Ipv4Addr::UNSPECIFIED, port).into(),
            courses_dir: data("GROOVERR_COURSES_DIR", "courses"),
            game_courses_dirs: game_folders(
                env::var("GROOVERR_GAME_COURSES_DIRS").ok().as_deref(),
            )?,
            playlists_dir: data("GROOVERR_PLAYLISTS_DIR", "playlists"),
            profiles_dir: data("GROOVERR_PROFILES_DIR", "profiles"),
            config_dir: folders.config,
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

/// Where all is, if no variable moves it.
#[derive(Debug, PartialEq)]
struct Folders {
    config: PathBuf,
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
        let only_ours = folder("GROOVERR_DATA_DIR").or_else(|| Some(of_service?.join("data")));
        if let Some(data) = only_ours {
            return Ok(Self {
                config,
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
