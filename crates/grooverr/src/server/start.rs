//! Starts and stops the server. The program and the tests use the same function.

use std::{fs, net::SocketAddr, sync::Arc};

use anyhow::{Context, Result};
use axum::{Router, middleware, routing::get};
use connectrpc::ConnectRpcService;
use grooverr_core::id;
use rustix::{fs::Mode, process::umask};
use tokio::{net::TcpListener, task::JoinHandle};
use tower_http::catch_panic::CatchPanicLayer;

use crate::{
    app::App,
    server::{
        call::{Before, answer_panic, check_origin},
        caller::Caller,
        config::Config,
        database::Db,
        error::Error,
        files::{self, Files},
        schema::Schema,
        time,
        work::Signals,
    },
};

/// A server that runs.
#[derive(Debug)]
pub struct Running {
    /// Where it listens.
    pub address: SocketAddr,
    /// All that its calls use.
    pub app: App,
    server: JoinHandle<std::io::Result<()>>,
}

/// Opens the database and starts to listen.
///
/// # Errors
///
/// If the database cannot be opened or upgraded, or the port is in use.
pub async fn start(config: Config) -> Result<Running> {
    umask(Mode::from_raw_mode(config.umask));
    let schema = Arc::new(Schema::load().context("the schema is wrong")?);
    let db = Db::open(&config.config_dir, Arc::clone(&schema))?;
    let app = App {
        config: Arc::new(config),
        db,
        files: Files::default(),
        signals: Signals::default(),
        schema,
    };
    delete_half_files(&app.config);
    add_first_library(&app).await?;
    let listener = TcpListener::bind(app.config.address).await;
    let listener = listener.with_context(|| format!("cannot listen on {}", app.config.address))?;
    let address = listener.local_addr()?;
    let stop = app.signals.stop.clone();
    let server = axum::serve(listener, routes(&app)).with_graceful_shutdown(stop.cancelled_owned());
    let server = tokio::spawn(server.into_future());
    tracing::info!(%address, "grooverr runs");
    Ok(Running {
        address,
        app,
        server,
    })
}

impl Running {
    /// Lets the calls and the workers finish their step, and closes the database.
    ///
    /// # Errors
    ///
    /// If the server had a fault while it ran.
    pub async fn stop(self) -> Result<()> {
        self.app.signals.stop.cancel();
        self.server.await??;
        Ok(())
    }
}

fn routes(app: &App) -> Router {
    let before = Before {
        schema: Arc::clone(&app.schema),
        db: app.db.clone(),
    };
    let api = ConnectRpcService::new(app.services()).with_interceptor(before);
    Router::new()
        .route("/ping", get(|| async { "pong" }))
        .fallback_service(api)
        .layer(middleware::from_fn(check_origin))
        .layer(CatchPanicLayer::custom(answer_panic))
}

/// A crash can leave them, and the game would see them.
fn delete_half_files(config: &Config) {
    for folder in [
        &config.playlists_dir,
        &config.profiles_dir,
        &config.courses_dir,
    ] {
        // A folder that is not there has none, and a disk that is gone is not a reason to stop.
        if let Err(error) = files::delete_half_files(folder) {
            tracing::debug!(folder = %folder.display(), %error, "cannot look for half files");
        }
    }
}

/// A new server has one library, so that a person must not name a folder that is only in the container.
async fn add_first_library(app: &App) -> Result<()> {
    let folder = &app.config.packs_dir;
    // A disk that is not there yet is not a reason to stop: the library says so.
    if let Err(error) = fs::create_dir_all(folder) {
        tracing::warn!(folder = %folder.display(), %error, "cannot make the folder of the packs");
    }
    let folder = folder
        .to_str()
        .context("the folder of the packs must have a name in UTF-8")?
        .to_owned();
    let name = folder.rsplit('/').next().unwrap_or_default();
    let path = format!("libraries/{}", id::from_name_and(name, &folder));
    let add = move |tx: &rusqlite::Transaction<'_>, _: &mut _| -> Result<(), Error> {
        // Whoever deleted it does not get it back: then there is a user.
        tx.execute(
            "INSERT INTO library (path, folder, create_time) SELECT ?, ?, ?
                WHERE NOT EXISTS (SELECT 1 FROM library) AND NOT EXISTS (SELECT 1 FROM user)",
            (path, folder, time::now()),
        )?;
        Ok(())
    };
    app.db.write(&Caller::server(), add).await?;
    Ok(())
}
