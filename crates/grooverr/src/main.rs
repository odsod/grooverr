//! The program.

use std::{
    env,
    io::{self, IsTerminal},
    path::Path,
};

use anyhow::{Context, Result, bail};
use grooverr::{
    api_key::create_for_agent,
    server::{config::Config, database::restore, start::start},
    user::password::reset_password,
};
use rustix::process::geteuid;
use tokio::signal::unix::{SignalKind, signal};
use tracing_subscriber::EnvFilter;

const HELP: &str = "\
Grooverr manages songs for DeadSync. It is a server with a web page.

  grooverr                                Starts the server
  grooverr create-api-key <user> <name>   Prints a new key for an agent, such as \"Laptop agent\". The server can run
  grooverr reset-password <user>          Prints a new password for a user who forgot it, and ends their logins. The server can run
  grooverr restore <copy>                 Puts a copy of the database from before an upgrade back. Stop the server first
  grooverr --help                         Shows this

The commands use the same variables as the server, such as `GROOVERR_CONFIG_DIR`. A server that runs has its guides at `/docs`.";

#[tokio::main]
async fn main() -> Result<()> {
    let arguments = env::args_os().skip(1).collect::<Vec<_>>();
    if arguments
        .iter()
        .any(|each| each == "--help" || each == "-h")
    {
        println!("{HELP}");
        return Ok(());
    }
    let log = EnvFilter::try_from_env("GROOVERR_LOG").unwrap_or_else(|_| EnvFilter::new("info"));
    // Without a terminal, such as in a container, the codes for colors would be in the text.
    tracing_subscriber::fmt()
        .with_env_filter(log)
        .with_ansi(io::stdout().is_terminal())
        .init();
    // The game could not change the files that root makes (ADR-0018).
    if geteuid().is_root() {
        bail!("do not start Grooverr as root: start it as the user who has the files of the game");
    }
    let config = Config::from_env()?;
    match arguments.as_slice() {
        [] => {}
        [command, copy] if command == "restore" => {
            restore(&config.config_dir, Path::new(copy))?;
            println!("The copy is in place. Start the Grooverr of its version, or a newer one.");
            return Ok(());
        }
        [command, user, name] if command == "create-api-key" => {
            let user = user.to_string_lossy();
            let key = create_for_agent(&config.config_dir, &user, &name.to_string_lossy())?;
            // Only the key is in the output, so that it can go into a file and nobody sees it.
            println!("{key}");
            eprintln!(
                "This is a key of `{user}`. It is not shown again. `{user}` can delete it in Settings."
            );
            return Ok(());
        }
        [command, user] if command == "reset-password" => {
            let user = user.to_string_lossy();
            let password = reset_password(&config.config_dir, &user).await?;
            // Only the password is in the output, so that a program can read it.
            println!("{password}");
            eprintln!(
                "This is the new password of `{user}`, and all their logins have ended. Log in with it, and then set your own in \
                 Settings."
            );
            return Ok(());
        }
        _ => bail!("there is no such command.\n\n{HELP}"),
    }
    let running = start(config).await?;
    // Docker sends SIGTERM, and a terminal SIGINT.
    let mut terminate = signal(SignalKind::terminate()).context("cannot listen for a stop")?;
    tokio::select! {
        _ = terminate.recv() => {}
        done = tokio::signal::ctrl_c() => done.context("cannot listen for a stop")?,
    }
    tracing::info!("Grooverr stops");
    running.stop().await
}
