//! The small files that a game and Grooverr share: profiles, playlists, favorites, scores and courses.
//!
//! Somebody can change them at any time, and a network disk does not say so. So a worker looks at all of them every 30
//! seconds. Each kind of file has a function `read_files` that brings its part of the index up to date for one game. It takes
//! the lock, so that no call changes a file meanwhile, and the profiles if the files are theirs.

use grooverr_proto::v1::Problem;

/// What is wrong with the files that such a function read.
#[derive(Debug, Default)]
pub struct Found {
    /// With the game itself.
    pub game_problems: Vec<Problem>,
    /// With a profile, each with its path.
    pub profile_problems: Vec<(String, Problem)>,
}

impl Found {
    /// Both together.
    pub fn add(&mut self, other: Self) {
        self.game_problems.extend(other.game_problems);
        self.profile_problems.extend(other.profile_problems);
    }
}
