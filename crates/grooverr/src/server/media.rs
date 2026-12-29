//! The addresses of files that are not calls, such as images.

/// The address of a file of a resource, such as `/media/packs/a-1/banner`.
#[must_use]
pub fn url(path: &str, kind: &str) -> String {
    format!("/media/{path}/{kind}")
}
