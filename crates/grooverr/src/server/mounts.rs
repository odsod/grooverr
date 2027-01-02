//! Which folders are lost with the container, because they are not connected to the computer (ADR-0018).

use std::{
    fs,
    path::{Path, PathBuf},
};

use grooverr_proto::v1::{Problem, problem::Reason};

use crate::server::{directory::real, problems};

/// What is connected to the container. Without a container, nothing is ever lost.
#[derive(Debug, Clone, Default)]
pub struct Mounts(Option<Vec<PathBuf>>);

impl Mounts {
    /// Asks the system. What is connected to a container does not change while it runs.
    #[must_use]
    pub fn read() -> Self {
        let table = fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
        let marks = ["/.dockerenv", "/run/.containerenv"];
        Self::parse(&table, marks.iter().any(|mark| Path::new(mark).exists()))
    }

    /// The same from the text of `/proc/self/mountinfo`. `has_mark` is for Docker and Podman, and others show it by the root.
    #[must_use]
    pub fn parse(table: &str, has_mark: bool) -> Self {
        let mut is_container = has_mark;
        let mut connected = Vec::new();
        for line in table.lines() {
            let Some(place) = line.split(' ').nth(4) else {
                continue;
            };
            if place == "/" {
                is_container |= line.contains(" - overlay ");
            } else {
                // The table writes these four as numbers, and a backslash last, because it is in the others.
                let place = place.replace("\\040", " ").replace("\\011", "\t");
                let place = place.replace("\\012", "\n").replace("\\134", "\\");
                connected.push(PathBuf::from(place));
            }
        }
        Self(is_container.then_some(connected))
    }

    /// `STORAGE_NOT_KEPT` if what is written in this directory is lost with the container.
    #[must_use]
    pub fn problem(&self, directory: &Path) -> Option<Problem> {
        let connected = self.0.as_ref()?;
        let place = real(directory);
        if connected
            .iter()
            .any(|connected| place.starts_with(connected))
        {
            return None;
        }
        let directory = directory.display().to_string();
        let message = format!(
            "All in `{directory}` is lost when the container is made again, because no folder of the computer is connected to it. \
             Start the container with a volume for it, such as `--volume /path/on/the/computer:{directory}`."
        );
        Some(Problem {
            directory: Some(directory),
            ..problems::new(Reason::STORAGE_NOT_KEPT, message)
        })
    }

    /// The same for a directory that is only above the games and the songs: it is enough if one of them is connected.
    #[must_use]
    pub fn problem_above(&self, directory: &Path) -> Option<Problem> {
        let place = real(directory);
        let mut connected = self.0.iter().flatten();
        let has_one = connected.any(|connected| connected.starts_with(&place));
        self.problem(directory).filter(|_| !has_one)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const IN_DOCKER: &str = "\
1 0 0:1 / / rw,relatime - overlay overlay rw,lowerdir=/a
2 1 0:2 / /proc rw - proc proc rw
3 1 8:1 /volumes/config /config rw - ext4 /dev/sda1 rw
4 1 8:1 /home/ann/my\\040games /data/my\\040games rw - ext4 /dev/sda1 rw
";

    #[test]
    fn only_what_is_connected_is_kept() {
        let mounts = Mounts::parse(IN_DOCKER, false);
        let is_lost = |place: &str| mounts.problem(Path::new(place)).is_some();
        assert!(!is_lost("/config"));
        assert!(!is_lost("/data/my games/songs"));
        assert!(is_lost("/data/songs"));
        assert!(is_lost("/data"));
        assert!(is_lost("/configuration"));
        let is_lost = |place: &str| mounts.problem_above(Path::new(place)).is_some();
        assert!(!is_lost("/data"), "a game in it is connected");
        assert!(is_lost("/other"));
    }

    #[test]
    fn without_a_container_all_is_kept() {
        let on_a_computer = "1 0 8:1 / / rw - ext4 /dev/sda1 rw\n";
        let kept = |has_mark| Mounts::parse(on_a_computer, has_mark).problem(Path::new("/data"));
        assert!(kept(false).is_none());
        // Docker on a disk with Btrfs has no overlay.
        assert!(kept(true).is_some());
    }
}
