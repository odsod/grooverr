///Shorthand for `OwnedView<GetSitePlayerRequestView<'static>>`.
pub type OwnedGetSitePlayerRequestView = ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::GetSitePlayerRequestView<'static>,
>;
///Shorthand for `OwnedView<SitePlayerView<'static>>`.
pub type OwnedSitePlayerView = ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::SitePlayerView<'static>,
>;
///Shorthand for `OwnedView<ListSitePlayersRequestView<'static>>`.
pub type OwnedListSitePlayersRequestView = ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::ListSitePlayersRequestView<'static>,
>;
///Shorthand for `OwnedView<ListSitePlayersResponseView<'static>>`.
pub type OwnedListSitePlayersResponseView = ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::ListSitePlayersResponseView<'static>,
>;
///Shorthand for `OwnedView<UpdateSitePlayerRequestView<'static>>`.
pub type OwnedUpdateSitePlayerRequestView = ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::UpdateSitePlayerRequestView<'static>,
>;
///Shorthand for `OwnedView<RefreshSitePlayerRequestView<'static>>`.
pub type OwnedRefreshSitePlayerRequestView = ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::RefreshSitePlayerRequestView<'static>,
>;
impl ::connectrpc::Encodable<crate::messages::grooverr::v1::SitePlayer>
for crate::messages::grooverr::v1::__buffa::view::SitePlayerView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::messages::grooverr::v1::SitePlayer>
for ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::SitePlayerView<'static>,
> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self.reborrow(), codec)
    }
    /// An `OwnedView` still holds the buffer it was decoded from, so
    /// its large fields can be handed to the response body by
    /// reference count instead of copied. The bare view impl above
    /// cannot do this: it has borrows but no buffer to name.
    fn encode_segments(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::connectrpc::EncodedBody, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body_segments(
            self.reborrow(),
            self.bytes(),
            codec,
        )
    }
}
impl ::connectrpc::Encodable<crate::messages::grooverr::v1::ListSitePlayersResponse>
for crate::messages::grooverr::v1::__buffa::view::ListSitePlayersResponseView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::messages::grooverr::v1::ListSitePlayersResponse>
for ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::ListSitePlayersResponseView<'static>,
> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self.reborrow(), codec)
    }
    /// An `OwnedView` still holds the buffer it was decoded from, so
    /// its large fields can be handed to the response body by
    /// reference count instead of copied. The bare view impl above
    /// cannot do this: it has borrows but no buffer to name.
    fn encode_segments(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::connectrpc::EncodedBody, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body_segments(
            self.reborrow(),
            self.bytes(),
            codec,
        )
    }
}
/// Full service name for this service.
pub const SITE_PLAYER_SERVICE_SERVICE_NAME: &str = "grooverr.v1.SitePlayerService";
/// Static [`Spec`](::connectrpc::Spec) for the `GetSitePlayer` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const SITE_PLAYER_SERVICE_GET_SITE_PLAYER_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/grooverr.v1.SitePlayerService/GetSitePlayer",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::NoSideEffects);
/// Static [`Spec`](::connectrpc::Spec) for the `ListSitePlayers` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const SITE_PLAYER_SERVICE_LIST_SITE_PLAYERS_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/grooverr.v1.SitePlayerService/ListSitePlayers",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::NoSideEffects);
/// Static [`Spec`](::connectrpc::Spec) for the `UpdateSitePlayer` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const SITE_PLAYER_SERVICE_UPDATE_SITE_PLAYER_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/grooverr.v1.SitePlayerService/UpdateSitePlayer",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::Idempotent);
/// Static [`Spec`](::connectrpc::Spec) for the `RefreshSitePlayer` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const SITE_PLAYER_SERVICE_REFRESH_SITE_PLAYER_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/grooverr.v1.SitePlayerService/RefreshSitePlayer",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::Idempotent);
/// Find people on sites such as ArrowCloud, and choose whose plays Grooverr reads. Only sites with `PLAYERS` in `provides` have them.
///
/// To have the plays of a person among their own here, find them with ListSitePlayers, and set `site_players` with UpdatePlayer. To find songs by
/// what somebody plays, set `monitored`, and call ListSitePlays, or use `played_by()` in the filter of ListPublications or ListPublicationSongs.
///
/// # Implementing handlers
///
/// Implement methods with plain `async fn`; the returned future satisfies
/// the `Send` bound automatically.
///
/// **Unary and server-streaming requests** arrive as
/// [`ServiceRequest<'_, Req>`](::connectrpc::ServiceRequest): a zero-copy
/// view of the request plus its body, valid for the duration of the call.
/// Fields are read directly (`request.name` is a `&str` into the decoded
/// buffer) and the borrow may be held across `.await` points. Anything
/// that must outlive the call — `tokio::spawn`, channels, server state,
/// or data captured by a returned response stream — takes owned data:
/// call `request.to_owned_message()` (or copy the specific fields)
/// first.
///
/// **Client-streaming and bidi requests** arrive as
/// [`InboundStream<Req>`](::connectrpc::InboundStream) — a
/// `ServiceStream` of [`StreamMessage`](::connectrpc::StreamMessage)s.
/// Each item owns its decoded buffer and is `Send + 'static`, so items
/// can be buffered or moved into spawned tasks; read fields zero-copy
/// through the generated accessor methods (`item.name()`) or `.view()`,
/// convert with `.to_owned_message()`, or yield an item back unchanged —
/// `StreamMessage<M>` implements `Encodable<M>`.
///
/// Request types resolved through `extern_path` (e.g. well-known types
/// from another crate) use the same wrappers; the crate that owns the
/// type must be generated with buffa ≥ 0.9.0 and views enabled so the
/// backing `HasMessageView` impl exists.
///
/// The `impl Encodable<Out>` return bound accepts the owned `Out`, the
/// generated `OutView<'_>` / `OwnedOutView`,
/// [`MaybeBorrowed`](::connectrpc::MaybeBorrowed), or
/// [`PreEncoded`](::connectrpc::PreEncoded) for handlers that encode a
/// non-`'static` view internally and pass the bytes across the handler
/// boundary. View bodies are not emitted for output types mapped via
/// `extern_path` (the impl would be an orphan); return owned for
/// WKT/extern outputs.
///
/// Server-streaming and bidi-streaming methods return
/// `ServiceStream<impl Encodable<Out> + Send + use<Self>>`. The
/// `use<Self>` precise-capturing clause excludes `&self`'s lifetime and
/// the request's lifetime (unary methods use `use<'a, Self>` and may
/// borrow from `&self`), so stream items must be `'static` and cannot
/// borrow from the request. To stream view-encoded data, encode each
/// item inside the stream body and yield
/// [`PreEncoded`](::connectrpc::PreEncoded) — see its `# Streaming
/// example` doc.
#[allow(clippy::type_complexity)]
pub trait SitePlayerService: ::std::marker::Send + ::std::marker::Sync + 'static {
    /// Gets a player of a site. If Grooverr does not read them, it asks the site.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn get_site_player<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::messages::grooverr::v1::GetSitePlayerRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::messages::grooverr::v1::SitePlayer,
            > + ::std::marker::Send + use<'a, Self>,
        >,
    > + ::std::marker::Send;
    /// Lists the players whose plays Grooverr reads. With `search()` it asks the sites for all who have that name, and saves none of them.
    ///
    /// Use `sites/-` as the parent for all sites that are on. If one of them fails, the results of the others are here, and `unreachable` names it.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn list_site_players<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::messages::grooverr::v1::ListSitePlayersRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::messages::grooverr::v1::ListSitePlayersResponse,
            > + ::std::marker::Send + use<'a, Self>,
        >,
    > + ::std::marker::Send;
    /// Sets `monitored`. It answers at once, and the plays are read in the background: see `state`. If it is turned off, and no Player has them
    /// in `site_players`, their plays are deleted here.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn update_site_player<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::messages::grooverr::v1::UpdateSitePlayerRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::messages::grooverr::v1::SitePlayer,
            > + ::std::marker::Send + use<'a, Self>,
        >,
    > + ::std::marker::Send;
    /// Reads the new plays now, such as after an evening of dancing. It answers at once, and the reading goes on in the background: `read_time` says when it is done.
    /// Without it, Grooverr reads them once a day. Fails with `INVALID_FIELD` if nobody has chosen them.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn refresh_site_player<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::messages::grooverr::v1::RefreshSitePlayerRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::messages::grooverr::v1::SitePlayer,
            > + ::std::marker::Send + use<'a, Self>,
        >,
    > + ::std::marker::Send;
}
/// Extension trait for registering a service implementation with a Router.
///
/// This trait is automatically implemented for all types that implement the service trait.
/// Prefer [`Router::add_service`](::connectrpc::Router::add_service) for
/// top-down registration; `register` remains available for compatibility
/// and cases where the service-first call shape is more convenient.
///
/// # Example
///
/// ```rust,ignore
/// use std::sync::Arc;
///
/// let service = Arc::new(MyServiceImpl);
/// let router = service.register(Router::new());
/// ```
pub trait SitePlayerServiceExt: SitePlayerService {
    /// Register this service implementation with a Router.
    ///
    /// Takes ownership of the `Arc<Self>` and returns a new Router with
    /// this service's methods registered.
    fn register(
        self: ::std::sync::Arc<Self>,
        router: ::connectrpc::Router,
    ) -> ::connectrpc::Router;
}
impl<S: SitePlayerService> SitePlayerServiceExt for S {
    fn register(
        self: ::std::sync::Arc<Self>,
        router: ::connectrpc::Router,
    ) -> ::connectrpc::Router {
        router
            .route_view_idempotent(
                SITE_PLAYER_SERVICE_SERVICE_NAME,
                "GetSitePlayer",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::messages::grooverr::v1::__buffa::view::GetSitePlayerRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::messages::grooverr::v1::GetSitePlayerRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.get_site_player(ctx, sreq)
                                .await?
                                .encode::<crate::messages::grooverr::v1::SitePlayer>(format)
                        }
                    })
                },
            )
            .with_spec(SITE_PLAYER_SERVICE_GET_SITE_PLAYER_SPEC)
            .route_view_idempotent(
                SITE_PLAYER_SERVICE_SERVICE_NAME,
                "ListSitePlayers",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::messages::grooverr::v1::__buffa::view::ListSitePlayersRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::messages::grooverr::v1::ListSitePlayersRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.list_site_players(ctx, sreq)
                                .await?
                                .encode::<
                                    crate::messages::grooverr::v1::ListSitePlayersResponse,
                                >(format)
                        }
                    })
                },
            )
            .with_spec(SITE_PLAYER_SERVICE_LIST_SITE_PLAYERS_SPEC)
            .route_view(
                SITE_PLAYER_SERVICE_SERVICE_NAME,
                "UpdateSitePlayer",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::messages::grooverr::v1::__buffa::view::UpdateSitePlayerRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::messages::grooverr::v1::UpdateSitePlayerRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.update_site_player(ctx, sreq)
                                .await?
                                .encode::<crate::messages::grooverr::v1::SitePlayer>(format)
                        }
                    })
                },
            )
            .with_spec(SITE_PLAYER_SERVICE_UPDATE_SITE_PLAYER_SPEC)
            .route_view(
                SITE_PLAYER_SERVICE_SERVICE_NAME,
                "RefreshSitePlayer",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::messages::grooverr::v1::__buffa::view::RefreshSitePlayerRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::messages::grooverr::v1::RefreshSitePlayerRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.refresh_site_player(ctx, sreq)
                                .await?
                                .encode::<crate::messages::grooverr::v1::SitePlayer>(format)
                        }
                    })
                },
            )
            .with_spec(SITE_PLAYER_SERVICE_REFRESH_SITE_PLAYER_SPEC)
    }
}
/// Type-inference marker used by [`Router::add_service`](::connectrpc::Router::add_service).
#[doc(hidden)]
pub struct SitePlayerServiceRegisterMarker;
impl<S: SitePlayerService> ::connectrpc::ServiceRegister<SitePlayerServiceRegisterMarker>
for ::std::sync::Arc<S> {
    fn register_service(self, router: ::connectrpc::Router) -> ::connectrpc::Router {
        <S as SitePlayerServiceExt>::register(self, router)
    }
}
/// Monomorphic dispatcher for `SitePlayerService`.
///
/// Unlike `.register(Router)` which type-erases each method into an `Arc<dyn ErasedHandler>` stored in a `HashMap`, this struct dispatches via a compile-time `match` on method name: no vtable, no hash lookup.
///
/// # Example
///
/// ```rust,ignore
/// use connectrpc::ConnectRpcService;
///
/// let server = SitePlayerServiceServer::new(MyImpl);
/// let service = ConnectRpcService::new(server);
/// // hand `service` to axum/hyper as a fallback_service
/// ```
pub struct SitePlayerServiceServer<T> {
    inner: ::std::sync::Arc<T>,
}
impl<T: SitePlayerService> SitePlayerServiceServer<T> {
    /// Wrap a service implementation in a monomorphic dispatcher.
    pub fn new(service: T) -> Self {
        Self {
            inner: ::std::sync::Arc::new(service),
        }
    }
    /// Wrap an already-`Arc`'d service implementation.
    pub fn from_arc(inner: ::std::sync::Arc<T>) -> Self {
        Self { inner }
    }
}
impl<T> ::std::clone::Clone for SitePlayerServiceServer<T> {
    fn clone(&self) -> Self {
        Self {
            inner: ::std::sync::Arc::clone(&self.inner),
        }
    }
}
impl<T: SitePlayerService> ::connectrpc::Dispatcher for SitePlayerServiceServer<T> {
    #[inline]
    fn lookup(
        &self,
        path: &str,
    ) -> ::std::option::Option<::connectrpc::dispatcher::codegen::MethodDescriptor> {
        let method = path.strip_prefix("grooverr.v1.SitePlayerService/")?;
        match method {
            "GetSitePlayer" => {
                ::std::option::Option::Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(true)
                        .with_spec(SITE_PLAYER_SERVICE_GET_SITE_PLAYER_SPEC),
                )
            }
            "ListSitePlayers" => {
                ::std::option::Option::Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(true)
                        .with_spec(SITE_PLAYER_SERVICE_LIST_SITE_PLAYERS_SPEC),
                )
            }
            "UpdateSitePlayer" => {
                ::std::option::Option::Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(false)
                        .with_spec(SITE_PLAYER_SERVICE_UPDATE_SITE_PLAYER_SPEC),
                )
            }
            "RefreshSitePlayer" => {
                ::std::option::Option::Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(false)
                        .with_spec(SITE_PLAYER_SERVICE_REFRESH_SITE_PLAYER_SPEC),
                )
            }
            _ => ::std::option::Option::None,
        }
    }
    fn call_unary(
        &self,
        path: &str,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::Payload,
        format: ::connectrpc::CodecFormat,
    ) -> ::connectrpc::dispatcher::codegen::UnaryResult {
        let ::std::option::Option::Some(method) = path
            .strip_prefix("grooverr.v1.SitePlayerService/") else {
            return ::connectrpc::dispatcher::codegen::unimplemented_unary(path);
        };
        let _ = (&ctx, &request, &format);
        match method {
            "GetSitePlayer" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                ::std::boxed::Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::messages::grooverr::v1::GetSitePlayerRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::messages::grooverr::v1::__buffa::view::GetSitePlayerRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::messages::grooverr::v1::GetSitePlayerRequest,
                    >::from_parts(&req, &body);
                    svc.get_site_player(ctx, req)
                        .await?
                        .encode::<crate::messages::grooverr::v1::SitePlayer>(format)
                })
            }
            "ListSitePlayers" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                ::std::boxed::Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::messages::grooverr::v1::ListSitePlayersRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::messages::grooverr::v1::__buffa::view::ListSitePlayersRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::messages::grooverr::v1::ListSitePlayersRequest,
                    >::from_parts(&req, &body);
                    svc.list_site_players(ctx, req)
                        .await?
                        .encode::<
                            crate::messages::grooverr::v1::ListSitePlayersResponse,
                        >(format)
                })
            }
            "UpdateSitePlayer" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                ::std::boxed::Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::messages::grooverr::v1::UpdateSitePlayerRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::messages::grooverr::v1::__buffa::view::UpdateSitePlayerRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::messages::grooverr::v1::UpdateSitePlayerRequest,
                    >::from_parts(&req, &body);
                    svc.update_site_player(ctx, req)
                        .await?
                        .encode::<crate::messages::grooverr::v1::SitePlayer>(format)
                })
            }
            "RefreshSitePlayer" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                ::std::boxed::Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::messages::grooverr::v1::RefreshSitePlayerRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::messages::grooverr::v1::__buffa::view::RefreshSitePlayerRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::messages::grooverr::v1::RefreshSitePlayerRequest,
                    >::from_parts(&req, &body);
                    svc.refresh_site_player(ctx, req)
                        .await?
                        .encode::<crate::messages::grooverr::v1::SitePlayer>(format)
                })
            }
            _ => ::connectrpc::dispatcher::codegen::unimplemented_unary(path),
        }
    }
    fn call_server_streaming(
        &self,
        path: &str,
        ctx: ::connectrpc::RequestContext,
        request: ::buffa::bytes::Bytes,
        format: ::connectrpc::CodecFormat,
    ) -> ::connectrpc::dispatcher::codegen::StreamingResult {
        let ::std::option::Option::Some(method) = path
            .strip_prefix("grooverr.v1.SitePlayerService/") else {
            return ::connectrpc::dispatcher::codegen::unimplemented_streaming(path);
        };
        let _ = (&ctx, &request, &format);
        match method {
            _ => ::connectrpc::dispatcher::codegen::unimplemented_streaming(path),
        }
    }
    fn call_client_streaming(
        &self,
        path: &str,
        ctx: ::connectrpc::RequestContext,
        requests: ::connectrpc::dispatcher::codegen::RequestStream,
        format: ::connectrpc::CodecFormat,
    ) -> ::connectrpc::dispatcher::codegen::UnaryResult {
        let ::std::option::Option::Some(method) = path
            .strip_prefix("grooverr.v1.SitePlayerService/") else {
            return ::connectrpc::dispatcher::codegen::unimplemented_unary(path);
        };
        let _ = (&ctx, &requests, &format);
        match method {
            _ => ::connectrpc::dispatcher::codegen::unimplemented_unary(path),
        }
    }
    fn call_bidi_streaming(
        &self,
        path: &str,
        ctx: ::connectrpc::RequestContext,
        requests: ::connectrpc::dispatcher::codegen::RequestStream,
        format: ::connectrpc::CodecFormat,
    ) -> ::connectrpc::dispatcher::codegen::StreamingResult {
        let ::std::option::Option::Some(method) = path
            .strip_prefix("grooverr.v1.SitePlayerService/") else {
            return ::connectrpc::dispatcher::codegen::unimplemented_streaming(path);
        };
        let _ = (&ctx, &requests, &format);
        match method {
            _ => ::connectrpc::dispatcher::codegen::unimplemented_streaming(path),
        }
    }
}
/// Client for this service.
///
/// Generic over `T: ClientTransport` whose response body error type
/// converts into `Box<dyn std::error::Error + Send + Sync>` (both built-in
/// transports qualify; a function generic over this client must repeat that
/// bound as `<T::ResponseBody as connectrpc::http_body::Body>::Error:
/// Into<Box<dyn std::error::Error + Send + Sync>>`). For
/// **gRPC** (HTTP/2), use `Http2Connection` — it has honest `poll_ready`
/// and composes with `tower::balance` for multi-connection load balancing.
/// For **Connect over HTTP/1.1** (or unknown protocol), use `HttpClient`.
///
/// # Example (gRPC / HTTP/2)
///
/// ```rust,ignore
/// use connectrpc::client::{Http2Connection, ClientConfig};
/// use connectrpc::Protocol;
///
/// let uri: http::Uri = "http://localhost:8080".parse()?;
/// let conn = Http2Connection::connect_plaintext(uri.clone()).await?.shared(1024);
/// let config = ClientConfig::new(uri).with_protocol(Protocol::Grpc);
///
/// let client = SitePlayerServiceClient::new(conn, config);
/// let response = client.get_site_player(request).await?;
/// ```
///
/// # Example (Connect / HTTP/1.1 or ALPN)
///
/// ```rust,ignore
/// use connectrpc::client::{HttpClient, ClientConfig};
///
/// let http = HttpClient::plaintext();  // cleartext http:// only
/// let config = ClientConfig::new("http://localhost:8080".parse()?);
///
/// let client = SitePlayerServiceClient::new(http, config);
/// let response = client.get_site_player(request).await?;
/// ```
///
/// # Working with the response
///
/// Unary calls return [`UnaryResponse<OwnedView<FooView>>`](::connectrpc::client::UnaryResponse).
/// [`view()`](::connectrpc::client::UnaryResponse::view) borrows the response
/// message, so field access is zero-copy:
///
/// ```rust,ignore
/// let resp = client.get_site_player(request).await?;
/// let name: &str = resp.view().name;  // borrow into the response buffer
/// ```
///
/// If you need the owned struct (e.g. to store or pass by value), use
/// [`into_owned()`](::connectrpc::client::UnaryResponse::into_owned):
///
/// ```rust,ignore
/// let owned = client.get_site_player(request).await?.into_owned();
/// ```
///
/// [`into_view()`](::connectrpc::client::UnaryResponse::into_view) keeps the
/// zero-copy decoded body (an `OwnedView`) without copying; field access on it
/// goes through `.reborrow()`. Streaming responses yield one
/// [`StreamMessage`](::connectrpc::StreamMessage) per received message from
/// `.message().await` — read fields zero-copy through the generated accessor
/// methods (`msg.name()`) or `.view()`, or convert with `.to_owned_message()`.
#[derive(Clone)]
pub struct SitePlayerServiceClient<T> {
    transport: T,
    config: ::connectrpc::client::ClientConfig,
}
impl<T> SitePlayerServiceClient<T>
where
    T: ::connectrpc::client::ClientTransport,
    <T::ResponseBody as ::connectrpc::http_body::Body>::Error: ::std::convert::Into<
        ::std::boxed::Box<
            dyn ::std::error::Error + ::std::marker::Send + ::std::marker::Sync,
        >,
    >,
{
    /// Create a new client with the given transport and configuration.
    pub fn new(transport: T, config: ::connectrpc::client::ClientConfig) -> Self {
        Self { transport, config }
    }
    /// Get the client configuration.
    pub fn config(&self) -> &::connectrpc::client::ClientConfig {
        &self.config
    }
    /// Get a mutable reference to the client configuration.
    pub fn config_mut(&mut self) -> &mut ::connectrpc::client::ClientConfig {
        &mut self.config
    }
    /// Call the GetSitePlayer RPC. Sends a request to /grooverr.v1.SitePlayerService/GetSitePlayer.
    pub async fn get_site_player(
        &self,
        request: crate::messages::grooverr::v1::GetSitePlayerRequest,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::SitePlayerView<'static>,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.get_site_player_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the GetSitePlayer RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn get_site_player_with_options(
        &self,
        request: crate::messages::grooverr::v1::GetSitePlayerRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::SitePlayerView<'static>,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                SITE_PLAYER_SERVICE_GET_SITE_PLAYER_SPEC
                    .with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
    /// Call the ListSitePlayers RPC. Sends a request to /grooverr.v1.SitePlayerService/ListSitePlayers.
    pub async fn list_site_players(
        &self,
        request: crate::messages::grooverr::v1::ListSitePlayersRequest,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::ListSitePlayersResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.list_site_players_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the ListSitePlayers RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn list_site_players_with_options(
        &self,
        request: crate::messages::grooverr::v1::ListSitePlayersRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::ListSitePlayersResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                SITE_PLAYER_SERVICE_LIST_SITE_PLAYERS_SPEC
                    .with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
    /// Call the UpdateSitePlayer RPC. Sends a request to /grooverr.v1.SitePlayerService/UpdateSitePlayer.
    pub async fn update_site_player(
        &self,
        request: crate::messages::grooverr::v1::UpdateSitePlayerRequest,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::SitePlayerView<'static>,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.update_site_player_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the UpdateSitePlayer RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn update_site_player_with_options(
        &self,
        request: crate::messages::grooverr::v1::UpdateSitePlayerRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::SitePlayerView<'static>,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                SITE_PLAYER_SERVICE_UPDATE_SITE_PLAYER_SPEC
                    .with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
    /// Call the RefreshSitePlayer RPC. Sends a request to /grooverr.v1.SitePlayerService/RefreshSitePlayer.
    pub async fn refresh_site_player(
        &self,
        request: crate::messages::grooverr::v1::RefreshSitePlayerRequest,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::SitePlayerView<'static>,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.refresh_site_player_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the RefreshSitePlayer RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn refresh_site_player_with_options(
        &self,
        request: crate::messages::grooverr::v1::RefreshSitePlayerRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::SitePlayerView<'static>,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                SITE_PLAYER_SERVICE_REFRESH_SITE_PLAYER_SPEC
                    .with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
}
