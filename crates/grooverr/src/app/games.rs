//! Reads what each game and Grooverr share, in the order in which one thing needs another (ADR-0056).

use std::path::Path;

use grooverr_proto::v1::game::Type;
use rusqlite::{Connection, Transaction};

use super::{App, itgmania};
use crate::{
    course, favorite, game, play, player, playlist,
    server::{
        caller::Caller,
        error::Error,
        files::{self, FilesLock},
        problems,
        small_files::Found,
        work::blocking,
    },
};

impl App {
    /// Reads the files that the games and Grooverr share, now and not only after 30 seconds.
    ///
    /// # Errors
    ///
    /// If the database cannot be used.
    pub async fn read_small_folders(&self) -> Result<(), Error> {
        let files = self.files.lock().await;
        for game in self.db.read(game::all).await? {
            self.read_game(&files, game.path.as_deref().unwrap_or_default())
                .await?;
        }
        Ok(())
    }

    /// Brings all that one game has up to date with its files.
    ///
    /// # Errors
    ///
    /// If the database cannot be used.
    pub(crate) async fn read_game(&self, files: &FilesLock, path: &str) -> Result<(), Error> {
        let wanted = path.to_owned();
        let game = self.db.read(move |conn| game::get(conn, &wanted)).await?;
        let directory = game.directory.clone().unwrap_or_default();
        // If its data folder is gone, that is one problem, and the index keeps all that it has.
        let look = blocking(move || Ok(std::fs::read_dir(&directory).map(|_| directory))).await?;
        let (found, writable) = match look {
            Ok(_) => self.read_files(files, &game).await?,
            Err(error) => {
                let directory = game.directory.as_deref().unwrap_or_default();
                let what = format!("cannot be read: {error}");
                let mut found = Found::default();
                found
                    .game_problems
                    .push(problems::storage_failed(directory, &what));
                (found, false)
            }
        };
        let path = path.to_owned();
        let save = move |tx: &Transaction<'_>, _: &mut _| {
            player::save_problems(tx, &path, &found.profile_problems)?;
            game::save_state(tx, &path, &found.game_problems, writable)
        };
        self.db.write(&Caller::server(), save).await?;
        Ok(())
    }

    /// Gives what is wrong, and if Grooverr can write in all folders of the game.
    async fn read_files(
        &self,
        files: &FilesLock,
        game: &grooverr_proto::v1::Game,
    ) -> Result<(Found, bool), Error> {
        let path = game.path.as_deref().unwrap_or_default();
        let folders = game::folders_of(game)?;
        let (mut found, profiles_there) = player::read_files(self, files, path, &folders).await?;
        // If the folder of the profiles is gone, so are all their files. That is no change, so none of them are looked for.
        let profiles = if profiles_there {
            let game = path.to_owned();
            let read = move |conn: &Connection| player::profiles_in(conn, &game);
            Some(self.db.read(read).await?)
        } else {
            None
        };
        let profiles = profiles.as_deref();
        found.add(playlist::read_files(self, files, path, &folders, profiles).await?);
        found.add(course::read_files(self, files, path, &folders).await?);
        let profiles = profiles.unwrap_or_default();
        if folders.kind == Type::DEADSYNC {
            found.add(favorite::read_files(self, files, profiles).await?);
            found.add(favorite::read_conflict_copies(self, profiles).await?);
            found.add(play::read_files(self, files, profiles).await?);
        } else {
            found.add(itgmania::read_files(self, files, game, &folders, profiles).await?);
        }
        let (writable, problems) = blocking(move || Ok(folders.writable())).await?;
        found.game_problems.extend(problems);
        let directory = game.directory.as_deref().unwrap_or_default();
        let not_kept = self.config.mounts.problem(Path::new(directory));
        found.game_problems.extend(not_kept);
        Ok((found, writable))
    }

    /// Deletes the half files that a crash left in the games, because the games would see them.
    pub(super) async fn delete_half_files(&self) -> Result<(), Error> {
        let games = self.db.read(game::all).await?;
        blocking(move || {
            for folders in games.iter().filter_map(|game| game::folders_of(game).ok()) {
                for folder in [&folders.profiles, &folders.courses, &folders.playlists] {
                    // A folder that is not there has none, and a disk that is gone is not a reason to stop.
                    if folders.check_writable(folder).is_ok()
                        && let Err(error) = files::delete_half_files(folder)
                    {
                        tracing::debug!(folder = %folder.display(), %error, "cannot look for half files");
                    }
                }
            }
            Ok(())
        })
        .await
    }
}

/// Marks all plays from games, so that they are made again. Call it if other ones count, or the order of the games changed.
///
/// # Errors
///
/// If the database cannot be written.
pub(crate) fn plays_changed(conn: &Connection) -> Result<(), Error> {
    let sql = "INSERT OR IGNORE INTO changed_chart (player, hash)
        SELECT player.path, score_file.hash FROM score_file
            JOIN game_profile ON game_profile.id = score_file.profile
            JOIN player ON player.id = game_profile.player";
    conn.execute(sql, [])?;
    Ok(())
}

/// Takes all that a game has out of the index. Its files stay as they are.
///
/// # Errors
///
/// If the database cannot be written.
pub(crate) fn forget_game(conn: &Connection, game: &str) -> Result<(), Error> {
    plays_changed(conn)?;
    for table in ["playlist", "course", "game_profile"] {
        conn.execute(&format!("DELETE FROM {table} WHERE game = ?"), [game])?;
    }
    player::settle(conn)
}
