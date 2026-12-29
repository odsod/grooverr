//! The program.

use std::io::{self, IsTerminal};

use anyhow::{Context, Result};
use grooverr::server::{config::Config, start::start};
use tokio::signal::unix::{SignalKind, signal};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<()> {
    let log = EnvFilter::try_from_env("GROOVERR_LOG").unwrap_or_else(|_| EnvFilter::new("info"));
    // Without a terminal, such as in a container, the codes for colors would be in the text.
    tracing_subscriber::fmt()
        .with_env_filter(log)
        .with_ansi(io::stdout().is_terminal())
        .init();
    let running = start(Config::from_env()?).await?;
    // Docker sends SIGTERM, and a terminal SIGINT.
    let mut terminate = signal(SignalKind::terminate()).context("cannot listen for a stop")?;
    tokio::select! {
        _ = terminate.recv() => {}
        done = tokio::signal::ctrl_c() => done.context("cannot listen for a stop")?,
    }
    tracing::info!("grooverr stops");
    running.stop().await
}
