//! One line in the log for each call (ADR-0012).

use std::{net::SocketAddr, time::Instant};

use axum::{
    extract::{ConnectInfo, Request},
    middleware::Next,
    response::Response,
};
use tracing::{Instrument, Span, field};

use crate::server::caller::Login;

/// Logs a call when it is answered. All that is logged during the call has the same fields in front.
///
/// The query is left out: a `GET` has the whole request in it.
pub async fn log_call(
    ConnectInfo(address): ConnectInfo<SocketAddr>,
    request: Request,
    next: Next,
) -> Response {
    let start = Instant::now();
    let path = request.uri().path();
    let path = path.strip_prefix("/grooverr.v1.").unwrap_or(path);
    // These come all the time, and say little.
    let quiet = path == "/ping" || path.starts_with("/media/");
    // Everybody can send this header, so it is next to the real address and not in its place.
    let forwarded_for = request.headers().get("x-forwarded-for");
    let span = tracing::info_span!(
        "call",
        path,
        address = %address.ip(),
        forwarded_for = forwarded_for.map(field::debug),
        caller = field::Empty,
        error = field::Empty,
    );
    let response = next.run(request).instrument(span.clone()).await;
    let _in_call = span.enter();
    let (status, ms) = (response.status().as_u16(), start.elapsed().as_millis());
    if quiet {
        tracing::debug!(status, ms, "answered");
    } else {
        tracing::info!(status, ms, "answered");
    }
    response
}

/// Adds who calls to the line of this call. The path of a login has the name of the user in it.
pub fn add_caller(login: &Login) {
    let (Login::ApiKey(path) | Login::Session(path)) = login;
    Span::current().record("caller", path);
}

/// Adds the code of an error to the line of this call. With gRPC, the status is 200 also for an error.
pub fn add_error(error: &connectrpc::ConnectError) {
    Span::current().record("error", field::debug(error.code));
}
