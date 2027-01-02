//! Where a game keeps its files (ADR-0057).

use std::{
    io,
    path::{Path, PathBuf},
};

use grooverr_deadsync::{
    itgmania,
    profile::{self, Profile},
};
use grooverr_proto::v1::{Problem, game::Type};

use crate::server::{
    files::{self, NotWritable, child},
    problems,
};

/// The folders of one game, by the names that the game gives them, in capitals or not. Each of them can be missing.
#[derive(Debug, Clone)]
pub struct Folders {
    /// Which game it is.
    pub kind: Type,
    /// The data folder.
    pub directory: PathBuf,
    /// With a folder for each profile.
    pub profiles: PathBuf,
    /// With the files of the courses.
    pub courses: PathBuf,
    /// With the playlists for everybody. Only `DeadSync` has them.
    pub playlists: PathBuf,
    /// With a file for each play of all players. Only the others have it, and only if it is on there.
    pub uploads: PathBuf,
}

impl Folders {
    /// Finds them.
    ///
    /// # Errors
    ///
    /// If the data folder cannot be read.
    pub fn find(kind: Type, directory: &Path) -> io::Result<Self> {
        let save = place(directory, "save")?;
        let profiles = match kind {
            Type::DEADSYNC => "profiles",
            _ => "LocalProfiles",
        };
        Ok(Self {
            kind,
            profiles: place(&save, profiles)?,
            uploads: place(&save, "Upload")?,
            courses: place(directory, "courses")?,
            playlists: place(directory, "playlists")?,
            directory: directory.to_owned(),
        })
    }

    /// If the game is there.
    #[must_use]
    pub fn are_there(&self) -> bool {
        self.profiles.is_dir()
    }

    /// Says why Grooverr cannot write in one of these folders, or make it, if it cannot.
    ///
    /// # Errors
    ///
    /// It is read-only, or there is a fault.
    pub fn check_writable(&self, folder: &Path) -> Result<(), NotWritable> {
        let mut above = folder
            .ancestors()
            .take_while(|above| above.starts_with(&self.directory));
        let Some(there) = above.find(|above| above.exists()) else {
            let name = self.directory.display().to_string();
            let problem = problems::storage_failed(&name, "is not there");
            return Err(NotWritable::Fault(Box::new(problem)));
        };
        check_writable(self.kind, there)
    }

    /// If Grooverr can write in all of them, and what a person must correct if not.
    #[must_use]
    pub fn writable(&self) -> (bool, Vec<Problem>) {
        let all = [&self.profiles, &self.courses, &self.playlists];
        let closed = all.map(|folder| self.check_writable(folder).err());
        let closed = closed.into_iter().flatten().collect::<Vec<_>>();
        if closed.is_empty() {
            return (true, Vec::new());
        }
        // If the data folder itself has the fault, it is one and not three.
        if let Err(NotWritable::Fault(problem)) = self.check_writable(&self.directory) {
            return (false, vec![*problem]);
        }
        let faults = closed.into_iter().filter_map(NotWritable::fault);
        (false, faults.collect())
    }
}

/// The same as [`files::check_writable`], for a folder of a game.
///
/// # Errors
///
/// It is read-only, or there is a fault.
pub fn check_writable(kind: Type, folder: &Path) -> Result<(), NotWritable> {
    // The others write some of their files anew at the end of a song, so what we wrote would be lost.
    if kind != Type::DEADSYNC {
        return Err(NotWritable::ReadOnly(folder.to_owned()));
    }
    files::check_writable(folder)
}

/// The profile in a folder of a game. Nothing if the folder is not one of a player.
///
/// # Errors
///
/// If a file is there and cannot be read.
pub fn read_profile(kind: Type, folder: &Path) -> io::Result<Option<Profile>> {
    match kind {
        Type::DEADSYNC => profile::read(folder),
        _ => itgmania::read_profile(folder),
    }
}

/// The name of the file there with the name of the player.
#[must_use]
pub fn profile_file(kind: Type) -> &'static str {
    match kind {
        Type::DEADSYNC => profile::FILE,
        _ => itgmania::PROFILE_FILE,
    }
}

fn place(folder: &Path, name: &str) -> io::Result<PathBuf> {
    Ok(child(folder, name)?.unwrap_or_else(|| folder.join(name)))
}
