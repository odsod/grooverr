//! The space on the disk of a song folder.

use std::path::Path;

use grooverr_proto::v1::{Problem, problem::Reason};
use rustix::fs::{StatVfs, statvfs};

use crate::server::problems;

const GB: u64 = 1_000_000_000;
/// Room for a large pack and its archive. On a small disk, a tenth of it counts, because else the warning is always there.
const ENOUGH: u64 = 10 * GB;

/// What Grooverr can use, and not what only the system can. Not there if it cannot be read.
pub fn free_bytes(directory: &Path) -> Option<i64> {
    i64::try_from(free_of(&statvfs(directory).ok()?)).ok()
}

/// The problem if the disk of this directory is almost full.
pub fn problem(directory: &Path) -> Option<Problem> {
    let disk = statvfs(directory).ok()?;
    let total = disk.f_blocks.saturating_mul(disk.f_frsize);
    low(&directory.display().to_string(), free_of(&disk), total)
}

fn free_of(disk: &StatVfs) -> u64 {
    disk.f_bavail.saturating_mul(disk.f_frsize)
}

/// `STORAGE_LOW`, if `free` bytes of `total` are too few.
pub fn low(directory: &str, free: u64, total: u64) -> Option<Problem> {
    if free >= ENOUGH.min(total / 10) {
        return None;
    }
    let tenths = free / (GB / 10);
    let message = format!(
        "The disk of `{directory}` has only {}.{} GB free.",
        tenths / 10,
        tenths % 10
    );
    Some(Problem {
        directory: Some(directory.to_owned()),
        ..problems::new(Reason::STORAGE_LOW, message)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_ac69_a_small_disk_warns_below_a_tenth_and_a_large_one_below_10_gb() {
        let is_low = |free, total| low("/packs", free, total).is_some();
        assert!(!is_low(9 * GB / 10, 8 * GB));
        assert!(is_low(7 * GB / 10, 8 * GB));
        assert!(!is_low(10 * GB, 22_000 * GB));
        assert!(is_low(10 * GB - 1, 22_000 * GB));
        // A disk that does not say how large it is.
        assert!(!is_low(0, 0));
        let message = low("/packs", 3 * GB / 2, 100 * GB).unwrap().message;
        assert_eq!(
            message.as_deref(),
            Some("The disk of `/packs` has only 1.5 GB free.")
        );
    }
}
