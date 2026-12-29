//! The web page: its files are in the program (ADR-0015).

use axum::{
    extract::Request,
    http::{Method, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use rust_embed::RustEmbed;

/// What `vite build` makes. A debug build reads the folder when it runs, so a new page needs no new program.
///
/// It can be missing, so that the server builds without Node. Then the page says how to make it.
#[derive(RustEmbed)]
#[folder = "$CARGO_MANIFEST_DIR/../../web/dist"]
#[allow_missing = true]
struct Files;

const INDEX: &str = "index.html";
/// The names of these files have a hash of their content, so a browser never asks for one again.
const HASHED: &str = "assets/";
/// Nothing comes from other sites, and no other site can show the page in a frame. Our components set styles while they
/// run, so only scripts are strict.
const POLICY: &str = "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; object-src 'none'; \
     base-uri 'none'; form-action 'self'; frame-ancestors 'none'";

/// Answers with a file of the page, before the API. An address without a file is one that the page itself knows, such as
/// `/charts`.
pub async fn serve(request: Request, next: Next) -> Response {
    let path = request.uri().path();
    let reads = [Method::GET, Method::HEAD].contains(request.method());
    if !reads || path.starts_with("/grooverr.") {
        return next.run(request).await;
    }
    let path = path.trim_start_matches('/');
    let is_hashed = path.starts_with(HASHED);
    let (name, file) = match Files::get(path) {
        Some(file) => (path, file),
        // A page that is older than the server asks for a file that is gone. HTML in its place would be a broken script.
        None if is_hashed => {
            return (StatusCode::NOT_FOUND, "There is no such file.\n").into_response();
        }
        None => match Files::get(INDEX) {
            Some(file) => (INDEX, file),
            None => return missing(),
        },
    };
    let etag = etag(&file.metadata.sha256_hash());
    let is_known = request
        .headers()
        .get(header::IF_NONE_MATCH)
        .is_some_and(|known| known.as_bytes() == etag.as_bytes());
    let cache = if is_hashed {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    let caching = [
        (header::CACHE_CONTROL, cache.to_owned()),
        (header::ETAG, etag),
    ];
    if is_known {
        return (StatusCode::NOT_MODIFIED, caching).into_response();
    }
    let content = [
        (header::CONTENT_TYPE, content_type(name)),
        (header::CONTENT_SECURITY_POLICY, POLICY),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
    ];
    (caching, content, file.data).into_response()
}

fn missing() -> Response {
    let text = "This Grooverr was built without its web page. Run `mise run web:build` and build it again. The API works: see /docs.\n";
    (StatusCode::NOT_FOUND, text).into_response()
}

/// Only for what `vite build` makes.
fn content_type(name: &str) -> &'static str {
    match name.rsplit('.').next() {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("woff2") => "font/woff2",
        Some("woff") => "font/woff",
        _ => "application/octet-stream",
    }
}

/// The start of the hash is enough to see a change.
fn etag(hash: &[u8; 32]) -> String {
    let start = hash[..8]
        .iter()
        .fold(0, |start, byte| start << 8 | u64::from(*byte));
    format!("\"{start:016x}\"")
}
