//! What each call needs.

mod order_series;

use std::{collections::BTreeSet, fs, sync::Arc, time::Duration};

use anyhow::{Context, Result};
use connectrpc::Router;
use grooverr_proto::v1::{
    ActivityServiceExt, ApiKeyServiceExt, ChartServiceExt, CourseServiceExt, DownloadServiceExt,
    EventServiceExt, FavoriteServiceExt, HealthIssueServiceExt, JobServiceExt, LibraryServiceExt,
    Pack, PackServiceExt, PlayServiceExt, PlayerServiceExt, PlaylistServiceExt,
    PublicationServiceExt, PublicationSongServiceExt, ReleaseServiceExt, SeriesServiceExt,
    SessionServiceExt, SitePlayServiceExt, SiteProfileServiceExt, SiteServiceExt, Song,
    SongServiceExt, StepArtistServiceExt, UserServiceExt, job::Type,
};
use rusqlite::{Connection, Transaction};
use tokio::{sync::Mutex, task::JoinHandle};

use crate::{
    chart, course, download, favorite, job, library,
    pack::{self, originals::Planned},
    play, player, playlist, publication_song, release, series,
    server::{
        caller::Caller,
        config::Config,
        database::Db,
        error::{self, Error},
        files::Files,
        media::MediaFile,
        schema::Schema,
        work::{Signal, Signals, blocking, start_worker},
    },
    site, song, step_artist,
};

pub(crate) use order_series::order_series;

/// What each call needs. It implements all services of the schema, each in the module with its name. A clone is the same
/// server.
#[derive(Debug, Clone)]
pub struct App {
    /// The directories and the waiting times.
    pub config: Arc<Config>,
    /// The database.
    pub db: Db,
    /// Changes files.
    pub files: Files,
    /// Only one refresh runs at a time.
    pub refreshing: Arc<Mutex<()>>,
    /// Wakes the workers.
    pub signals: Signals,
    /// What the schema says.
    pub schema: Arc<Schema>,
    /// The sites that Grooverr asks for songs.
    pub readers: Arc<grooverr_sites::SiteReaders>,
    /// Lets only one call at a time ask a site for an answer that is saved.
    pub locks: site::answer::Locks,
    /// The cache of previews of releases.
    pub previews: release::preview::PreviewCache,
    /// How many failures in a row each site had, in memory.
    pub retries: site::Retries,
}

/// Brings what is worked out from all songs up to date. Call it after songs came or went.
///
/// # Errors
///
/// If the database cannot be written.
pub fn settle(conn: &Connection) -> Result<(), Error> {
    pack::settle(conn)?;
    song::settle(conn)?;
    chart::settle(conn)?;
    step_artist::link_credits(conn)
}

/// Locks files, plans the change, changes the files, reads the packs again and records the activity.
pub(crate) async fn change_packs(
    app: &App,
    caller: Caller,
    plan: impl FnOnce(&Connection) -> Result<(Vec<String>, Planned), Error> + Send + 'static,
) -> Result<Vec<Pack>, Error> {
    let _only_one = app.refreshing.lock().await;
    let files = app.files.lock().await;
    let (paths, planned) = app.db.read(plan).await?;
    if planned.is_empty() {
        return app.db.read(move |conn| pack::get_all(conn, &paths)).await;
    }
    let written = {
        let files = files.clone();
        blocking(move || planned.apply(&files)).await
    };
    if let Err(error) = written {
        if let Err(reload) = library::refresh::reload_packs(app, paths, &Caller::server()).await {
            tracing::warn!(%reload, "cannot read the packs again after a failed change");
        }
        return Err(error);
    }
    library::refresh::reload_packs(app, paths, &caller).await
}

/// The same for some songs, which can be in different packs. Gives the songs after the change, in this order.
pub(crate) async fn change_songs(
    app: &App,
    caller: Caller,
    songs: Vec<String>,
    plan: impl FnOnce(&Connection) -> Result<(BTreeSet<String>, Planned), Error> + Send + 'static,
) -> Result<Vec<Song>, Error> {
    let plan = move |conn: &Connection| {
        let (packs, planned) = plan(conn)?;
        Ok((packs.into_iter().collect(), planned))
    };
    change_packs(app, caller, plan).await?;
    let read = move |conn: &Connection| songs.iter().map(|path| song::get(conn, path)).collect();
    app.db.read(read).await
}

impl App {
    /// Makes an app with the work that is not done yet.
    ///
    /// # Errors
    ///
    /// If the system has no certificates to check web sites with.
    pub fn new(config: Config, db: Db, schema: Arc<Schema>) -> Result<Self> {
        let web = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(30))
            .build()
            .context("Cannot make the web client")?;
        let readers = Arc::new(grooverr_sites::SiteReaders::new(
            web,
            config.site_urls.clone(),
            config.site_delay,
            grooverr_deadsync::song::title,
        ));
        Ok(Self {
            config: Arc::new(config),
            db,
            files: Files::default(),
            refreshing: Arc::default(),
            signals: Signals::default(),
            schema,
            readers,
            locks: site::answer::Locks::default(),
            previews: release::preview::PreviewCache::default(),
            retries: site::Retries::default(),
        })
    }

    /// All services of the schema.
    #[must_use]
    pub fn services(&self) -> Router {
        let app = Arc::new(self.clone());
        let mut router = Router::new();
        router = ActivityServiceExt::register(Arc::clone(&app), router);
        router = ApiKeyServiceExt::register(Arc::clone(&app), router);
        router = ChartServiceExt::register(Arc::clone(&app), router);
        router = CourseServiceExt::register(Arc::clone(&app), router);
        router = DownloadServiceExt::register(Arc::clone(&app), router);
        router = EventServiceExt::register(Arc::clone(&app), router);
        router = FavoriteServiceExt::register(Arc::clone(&app), router);
        router = HealthIssueServiceExt::register(Arc::clone(&app), router);
        router = JobServiceExt::register(Arc::clone(&app), router);
        router = LibraryServiceExt::register(Arc::clone(&app), router);
        router = SiteServiceExt::register(Arc::clone(&app), router);
        router = SitePlayServiceExt::register(Arc::clone(&app), router);
        router = SiteProfileServiceExt::register(Arc::clone(&app), router);
        router = PackServiceExt::register(Arc::clone(&app), router);
        router = PlayerServiceExt::register(Arc::clone(&app), router);
        router = PlaylistServiceExt::register(Arc::clone(&app), router);
        router = PublicationServiceExt::register(Arc::clone(&app), router);
        router = PublicationSongServiceExt::register(Arc::clone(&app), router);
        router = ReleaseServiceExt::register(Arc::clone(&app), router);
        router = PlayServiceExt::register(Arc::clone(&app), router);
        router = SeriesServiceExt::register(Arc::clone(&app), router);
        router = SessionServiceExt::register(Arc::clone(&app), router);
        router = SongServiceExt::register(Arc::clone(&app), router);
        router = StepArtistServiceExt::register(Arc::clone(&app), router);
        router = UserServiceExt::register(Arc::clone(&app), router);
        router
    }

    /// Makes the directory of the library, so that a new server has a place for the first download.
    async fn make_library(&self) -> Result<()> {
        let directory = self.config.packs_dir.clone();
        blocking(move || {
            // A disk that is not there yet is not a reason to stop: the library says so.
            if let Err(error) = fs::create_dir_all(&directory) {
                tracing::warn!(directory = %directory.display(), %error, "cannot make the directory of the library");
            }
            Ok(())
        })
        .await?;
        Ok(())
    }

    /// Makes the rows of the sites that this version knows, and keeps the rows that are there.
    async fn add_sites(&self) -> Result<()> {
        let catalogue = self.config.catalogue;
        let add = move |tx: &Transaction<'_>, _: &mut _| site::ensure(tx, catalogue);
        self.db.write(&Caller::server(), add).await?;
        Ok(())
    }

    /// What must be done before the workers start. After an upgrade the index is empty: before the playlists and hearts are
    /// read, a filter would find none.
    ///
    /// # Errors
    ///
    /// If the database cannot be used.
    pub async fn prepare(&self) -> Result<()> {
        self.make_library().await?;
        self.add_sites().await?;
        self.read_small_folders().await?;
        download::clean::clean(self, true).await?;
        self.db
            .write(&Caller::server(), |tx, _| job::run::stop_old(tx))
            .await?;
        Ok(())
    }

    /// Starts all work in the background (ADR-0028).
    #[must_use]
    pub fn start_workers(&self) -> Vec<JoinHandle<()>> {
        let watched = Arc::new(Mutex::new(None));
        let refresh = move |app: Self| {
            let watched = Arc::clone(&watched);
            async move {
                let next = job::run::run(&app, Type::LIBRARY_REFRESH, library::PATH).await?;
                let mut watched = watched.lock().await;
                *watched = library::watch::watch(&app, watched.take()).await;
                Ok(next)
            }
        };
        let quiet = |app: Self| async move {
            library::watch::wait_until_quiet(&app).await;
            Ok(None)
        };
        let small = |app: Self| async move {
            app.read_small_folders().await?;
            Ok(Some(app.config.small_folders_every))
        };
        let downloads = |app: Self| async move { download::worker::run(&app).await };
        let catalogue = |app: Self| async move { publication_song::run(&app).await };
        let plays = |app: Self| async move { play::run(&app).await };
        let measurement = |app: Self| async move {
            job::run::run(&app, Type::LIBRARY_SYNC_MEASUREMENT, library::PATH).await
        };
        let signals = &self.signals;
        let mut workers = vec![
            self.start_worker("refresh", &signals.refresh, refresh),
            self.start_worker("folder changes", &signals.folder_change, quiet),
            self.start_worker("small folders", &signals.small_folders, small),
            self.start_worker("downloads", &signals.downloads, downloads),
            self.start_worker("plays", &signals.plays, plays),
            self.start_worker("sync measurement", &signals.measurement, measurement),
        ];
        if self.config.catalogue {
            workers.push(self.start_worker("catalogue", &signals.catalogue, catalogue));
        }
        for info in grooverr_sites::sites() {
            if self.readers.site(info.id).is_err() {
                continue;
            }
            let path = info.path();
            let work = move |app: Self| {
                let path = path.clone();
                async move {
                    grooverr_sites::site_worker(async move {
                        job::run::run(&app, Type::SITE_REFRESH, &path).await
                    })
                    .await
                }
            };
            if let Some(signal) = signals.sites.get(&info.path()) {
                workers.push(self.start_worker(info.id, signal, work));
            }
        }
        workers
    }

    /// Reads the files that the game and Grooverr share, now and not only after 30 seconds.
    ///
    /// # Errors
    ///
    /// If the database cannot be used.
    pub async fn read_small_folders(&self) -> Result<(), Error> {
        let files = self.files.lock().await;
        let read = player::read_files(self, &files).await?;
        // If the folder of the players is gone, so are all their files. That is no change, so none of them are looked for.
        let players = match read {
            Some(_) => Some(self.db.read(player::folders).await?),
            None => None,
        };
        let players = players.as_deref();
        let mut found = read.unwrap_or_default();
        found.add(playlist::read_files(self, &files, players).await?);
        found.add(course::read_files(self, &files).await?);
        found.add(favorite::read_files(self, &files, players).await?);
        found.add(favorite::read_conflict_copies(self, players).await?);
        found.add(play::read_files(self, &files, players).await?);
        let players_there = players.is_some();
        let save = move |tx: &Transaction<'_>, _: &mut _| {
            if players_there {
                player::save_problems(tx, &found.player_problems)?;
            }
            Ok(())
        };
        self.db.write(&Caller::server(), save).await?;
        Ok(())
    }

    /// The file at `/media/{path}/{kind}`. Each module knows those of its resources.
    ///
    /// # Errors
    ///
    /// `NOT_FOUND`.
    pub async fn media_file(&self, path: &str, kind: &str) -> Result<MediaFile, Error> {
        let missing = error::not_found(path);
        if let Some(found) = release::preview::media_file(self, path, kind).await? {
            return Ok(found);
        }
        let courses = self.config.courses_dir.clone();
        let packs = self.config.packs_dir.clone();
        let (path, kind) = (path.to_owned(), kind.to_owned());
        let find = move |conn: &Connection| match path.split('/').collect::<Vec<_>>().as_slice() {
            ["packs", _] => pack::media_file(conn, &packs, &path, &kind),
            ["packs", _, "songs", _] => song::media_file(conn, &packs, &path, &kind),
            ["series", _] => series::media_file(conn, &packs, &path, &kind),
            ["courses", _] => course::media_file(conn, &courses, &path, &kind),
            _ => Ok(None),
        };
        self.db.read(find).await?.ok_or(missing)
    }

    fn start_worker<F: Future<Output = Result<Option<Duration>, Error>> + Send>(
        &self,
        name: &'static str,
        signal: &Signal,
        work: impl Fn(Self) -> F + Send + Sync + 'static,
    ) -> JoinHandle<()> {
        let app = self.clone();
        let work = move || work(app.clone());
        start_worker(
            name,
            signal.clone(),
            self.signals.stop.clone(),
            self.config.restart_after,
            self.db.clone(),
            work,
        )
    }
}
