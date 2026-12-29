//! Starts and stops the server. The program and the tests use the same function.

use std::{net::SocketAddr, sync::Arc};

use anyhow::{Context, Result};
use axum::{
    Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderMap, StatusCode},
    middleware,
    routing::{get, post},
};
use connectrpc::ConnectRpcService;
use rustix::{fs::Mode, process::umask};
use serde_json::{Value, json};
use tokio::{net::TcpListener, task::JoinHandle};
use tower_http::compression::CompressionLayer;

use crate::{
    app::App,
    server::{
        call::{Before, catch_panic, check_origin},
        config::Config,
        database::Db,
        docs, files,
        log::log_call,
        media,
        schema::Schema,
        web,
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
    workers: Vec<JoinHandle<()>>,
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
    let app = App::new(config, db, schema)?;
    delete_half_files(&app.config);
    app.prepare().await?;
    let listener = TcpListener::bind(app.config.address).await;
    let listener = listener.with_context(|| format!("cannot listen on {}", app.config.address))?;
    let address = listener.local_addr()?;
    let stop = app.signals.stop.clone();
    let routes = routes(&app).into_make_service_with_connect_info::<SocketAddr>();
    let server = axum::serve(listener, routes).with_graceful_shutdown(stop.cancelled_owned());
    let server = tokio::spawn(server.into_future());
    tracing::info!(%address, "Grooverr runs");
    let workers = app.start_workers();
    Ok(Running {
        address,
        app,
        server,
        workers,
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
        for worker in self.workers {
            worker.await?;
        }
        Ok(())
    }
}

fn routes(app: &App) -> Router {
    let before = Before {
        schema: Arc::clone(&app.schema),
        db: app.db.clone(),
    };
    let api = ConnectRpcService::new(app.services()).with_interceptor(before);
    let upload_app = app.clone();
    let upload = move |Path(file_name): Path<String>, headers: HeaderMap, body: Body| {
        let app = upload_app.clone();
        async move { app.upload_file(&headers, file_name, body).await }
    };
    // It compresses the page. The API does that itself, and nothing is compressed twice.
    let page_or_api = Router::new()
        .fallback_service(api)
        .layer(middleware::from_fn(web::serve))
        .layer(CompressionLayer::new());
    Router::new()
        .merge(media::router(app))
        .merge(docs::router(Arc::clone(&app.schema)))
        .route(
            "/uploads/{file_name}",
            post(upload).layer(DefaultBodyLimit::disable()),
        )
        .route("/ping", get(ping).with_state(app.db.clone()))
        .fallback_service(page_or_api)
        .layer(middleware::from_fn(check_origin))
        .layer(middleware::from_fn_with_state(app.db.clone(), catch_panic))
        .layer(middleware::from_fn(log_call))
}

/// Says without a login if the server and its database work (ADR-0018).
async fn ping(State(db): State<Db>) -> (StatusCode, Json<Value>) {
    let read = db.read(|conn| Ok(conn.query_row("SELECT count(*) FROM user", [], |_| Ok(()))?));
    let (code, status) = match read.await {
        Ok(()) => (StatusCode::OK, "OK"),
        Err(error) => {
            tracing::warn!(%error, "ping failed, because the database does not work");
            (StatusCode::SERVICE_UNAVAILABLE, "ERROR")
        }
    };
    // Only a release has a version of its own (ADR-0018).
    let version = option_env!("GROOVERR_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"));
    (code, Json(json!({"status": status, "version": version})))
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
