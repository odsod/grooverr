//! The step before all methods: one interceptor, which puts the others in order (ADR-0027).

use std::sync::Arc;

use axum::{
    extract::Request,
    http::{Method as HttpMethod, header},
    middleware::Next as NextLayer,
    response::{IntoResponse, Response},
};
use connectrpc::{
    ConnectError, Interceptor, Next,
    interceptor::{RequestHead, UnaryRequest, UnaryResponse},
};

use crate::server::{
    access,
    caller::Caller,
    database::Db,
    error::{self, Error},
    prepare,
    schema::Schema,
};

/// Checks each call before its method runs.
#[derive(Debug)]
pub struct Before {
    /// What the schema says about the methods.
    pub schema: Arc<Schema>,
    /// For the login and the owners.
    pub db: Db,
}

#[connectrpc::async_trait]
impl Interceptor for Before {
    /// Who calls. The body is not read yet, so somebody without a login cannot send much.
    async fn intercept_head(&self, head: &mut RequestHead<'_>) -> Result<(), ConnectError> {
        // A path that is not in the schema gets the usual answer of the library: there is no such method.
        if let Some(method) = self.schema.method(head.path()) {
            let caller = access::find_caller(&self.db, method, head.headers()).await?;
            head.extensions_mut().insert(caller);
        }
        Ok(())
    }

    async fn intercept_unary(
        &self,
        req: UnaryRequest,
        next: Next<'_>,
    ) -> Result<UnaryResponse, ConnectError> {
        let path = req.ctx.path().unwrap_or_default().to_owned();
        let Some(method) = self.schema.method(&path) else {
            return next.run(req).await;
        };
        let caller = Caller::of(&req.ctx).clone();
        let format = req.payload.format();
        let prepared =
            prepare::prepare(&self.schema, method, &caller, req.payload.bytes(), format)?;
        let schema = Arc::clone(&self.schema);
        let check = move |conn: &rusqlite::Connection| {
            let method = schema.method(&path).expect("it was found before");
            access::check_owners(conn, method, &caller, &prepared.owners)
        };
        self.db.read(check).await?;
        next.run(UnaryRequest::new(req.ctx, prepared.body, format))
            .await
    }
}

/// Refuses a call with a cookie that another page sent (ADR-0012). For all routes, also uploads.
///
/// `SameSite` alone is not enough: for a browser, all ports of a host are one site.
pub async fn check_origin(request: Request, next: NextLayer) -> Response {
    let headers = request.headers();
    let reads = [HttpMethod::GET, HttpMethod::HEAD].contains(request.method());
    let has_cookie =
        access::session_cookie(headers).is_some() && !headers.contains_key(header::AUTHORIZATION);
    if has_cookie && !reads {
        let text = |name| {
            headers
                .get(name)
                .and_then(|value: &axum::http::HeaderValue| value.to_str().ok())
        };
        let origin = text(header::ORIGIN).unwrap_or("no page");
        let host = origin.split_once("://").map(|(_, host)| host);
        if host.is_none() || host != text(header::HOST) {
            let why = format!(
                "A call with the cookie of a session must come from the page of grooverr, not from {origin}."
            );
            return ConnectError::from(error::not_signed_in(&why)).into_response();
        }
    }
    next.run(request).await
}

/// The answer after a panic in a call. Only that call fails.
#[must_use]
#[expect(
    clippy::needless_pass_by_value,
    reason = "the layer for panics gives it like this"
)]
pub fn answer_panic(panic: Box<dyn std::any::Any + Send>) -> Response {
    ConnectError::from(error_of_panic(&*panic)).into_response()
}

/// A panic as an error, with its text in the log.
#[must_use]
pub fn error_of_panic(panic: &(dyn std::any::Any + Send)) -> Error {
    let text = panic.downcast_ref::<String>().map(String::as_str);
    let text = text
        .or_else(|| panic.downcast_ref::<&str>().copied())
        .unwrap_or("no text");
    error::internal(&format!("panic: {text}"))
}
