//! The program.

use std::{
    env,
    io::{self, IsTerminal},
    path::Path,
};

use anyhow::{Context, Result, bail};
use grooverr::server::{config::Config, database::restore, start::start};
use rustix::process::geteuid;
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
    // The game could not change the files that root makes (ADR-0018).
    if geteuid().is_root() {
        bail!("do not start grooverr as root: start it as the user who has the files of the game");
    }
    let config = Config::from_env()?;
    let arguments = env::args_os().skip(1).collect::<Vec<_>>();
    match arguments.as_slice() {
        [] => {}
        [command, copy] if command == "restore" => {
            restore(&config.config_dir, Path::new(copy))?;
            println!("The copy is in place. Start the grooverr of its version, or a newer one.");
            return Ok(());
        }
        _ => bail!("start grooverr without arguments, or with `restore <copy>`"),
    }
    let running = start(config).await?;
    // Docker sends SIGTERM, and a terminal SIGINT.
    let mut terminate = signal(SignalKind::terminate()).context("cannot listen for a stop")?;
    tokio::select! {
        _ = terminate.recv() => {}
        done = tokio::signal::ctrl_c() => done.context("cannot listen for a stop")?,
    }
    tracing::info!("grooverr stops");
    running.stop().await
}
