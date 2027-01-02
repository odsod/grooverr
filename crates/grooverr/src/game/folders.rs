//! Where a game keeps its files (ADR-0055).

use std::{
    io,
    path::{Path, PathBuf},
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
    /// With the playlists for everybody.
    pub playlists: PathBuf,
}

impl Folders {
    /// Finds them.
    ///
    /// # Errors
    ///
    /// If the data folder cannot be read.
    pub fn find(kind: Type, directory: &Path) -> io::Result<Self> {
        Ok(Self {
            kind,
            profiles: place(&place(directory, "save")?, "profiles")?,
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

fn place(folder: &Path, name: &str) -> io::Result<PathBuf> {
    Ok(child(folder, name)?.unwrap_or_else(|| folder.join(name)))
}
