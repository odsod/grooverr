//! The step before all methods: one interceptor, which puts the others in order (ADR-0027).

use std::{panic::AssertUnwindSafe, sync::Arc};

use axum::{
    extract::{Request, State},
    http::{Method as HttpMethod, header},
    middleware::Next as NextLayer,
    response::{IntoResponse, Response},
};
use connectrpc::{
    ConnectError, Interceptor, Next,
    interceptor::{RequestHead, UnaryRequest, UnaryResponse},
};
use futures_util::FutureExt;
use grooverr_proto::v1::problem::Reason;

use crate::server::{
    access,
    caller::Caller,
    database::Db,
    error::{self, Error},
    log, prepare, problems,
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
        let Some(method) = self.schema.method(head.path()) else {
            let path = head.path();
            let name = path.rsplit('/').next().unwrap_or(path);
            let names = self
                .schema
                .methods()
                .into_values()
                .map(|method| method.name.as_str());
            let nearest = prepare::nearest(name, names);
            return Err(error::unknown_method(name, nearest).into());
        };
        let caller = access::find_caller(&self.db, method, head.headers())
            .await
            .map_err(ConnectError::from)
            .inspect_err(log::add_error)?;
        head.extensions_mut().insert(caller);
        Ok(())
    }

    async fn intercept_unary(
        &self,
        req: UnaryRequest,
        next: Next<'_>,
    ) -> Result<UnaryResponse, ConnectError> {
        let path = req.ctx.path().unwrap_or_default();
        let Some(method) = self.schema.method(path) else {
            return next.run(req).await;
        };
        let answer = async {
            let caller = Caller::of(&req.ctx).clone();
            let format = req.payload.format();
            let prepared =
                prepare::prepare(&self.schema, method, &caller, req.payload.bytes(), format)?;
            access::check_owners(&self.db, method, &caller, prepared.owners).await?;
            next.run(UnaryRequest::new(req.ctx, prepared.body, format))
                .await
        };
        answer
            .await
            .map_err(|error| error::add_page(error, &method.name))
            .inspect_err(log::add_error)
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
                "A call with the cookie of a session must come from the page of Grooverr, not from {origin}."
            );
            return ConnectError::from(error::not_signed_in(&why)).into_response();
        }
    }
    next.run(request).await
}

/// The answer after a panic in a call. Only that call fails, and the panic is a health issue.
pub async fn catch_panic(State(db): State<Db>, request: Request, next: NextLayer) -> Response {
    match AssertUnwindSafe(next.run(request)).catch_unwind().await {
        Ok(response) => response,
        Err(panic) => {
            let error = error_of_panic(&*panic);
            let what = format!(
                "A call failed with a fault: {}. The log has more.",
                panic_text(&*panic)
            );
            let problem = problems::new(Reason::UNEXPECTED, what);
            let recorded = db
                .write(&Caller::server(), move |tx, _| {
                    problems::set(tx, "panic", &[problem])
                })
                .await;
            if let Err(error) = recorded {
                tracing::warn!(%error, "cannot record a panic");
            }
            ConnectError::from(error).into_response()
        }
    }
}

/// A panic as an error, with its text in the log.
#[must_use]
pub fn error_of_panic(panic: &(dyn std::any::Any + Send)) -> Error {
    error::internal(&format!("panic: {}", panic_text(panic)))
}

fn panic_text(panic: &(dyn std::any::Any + Send)) -> &str {
    panic
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| panic.downcast_ref::<&str>().copied())
        .unwrap_or("no text")
}
