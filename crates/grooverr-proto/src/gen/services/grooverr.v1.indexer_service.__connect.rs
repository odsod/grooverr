///Shorthand for `OwnedView<GetIndexerRequestView<'static>>`.
pub type OwnedGetIndexerRequestView = ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::GetIndexerRequestView<'static>,
>;
///Shorthand for `OwnedView<IndexerView<'static>>`.
pub type OwnedIndexerView = ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::IndexerView<'static>,
>;
///Shorthand for `OwnedView<ListIndexersRequestView<'static>>`.
pub type OwnedListIndexersRequestView = ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::ListIndexersRequestView<'static>,
>;
///Shorthand for `OwnedView<ListIndexersResponseView<'static>>`.
pub type OwnedListIndexersResponseView = ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::ListIndexersResponseView<'static>,
>;
///Shorthand for `OwnedView<UpdateIndexerRequestView<'static>>`.
pub type OwnedUpdateIndexerRequestView = ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::UpdateIndexerRequestView<'static>,
>;
///Shorthand for `OwnedView<BatchUpdateIndexersRequestView<'static>>`.
pub type OwnedBatchUpdateIndexersRequestView = ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::BatchUpdateIndexersRequestView<'static>,
>;
///Shorthand for `OwnedView<BatchUpdateIndexersResponseView<'static>>`.
pub type OwnedBatchUpdateIndexersResponseView = ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::BatchUpdateIndexersResponseView<
        'static,
    >,
>;
///Shorthand for `OwnedView<RefreshIndexerRequestView<'static>>`.
pub type OwnedRefreshIndexerRequestView = ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::RefreshIndexerRequestView<'static>,
>;
///Shorthand for `OwnedView<TestIndexerRequestView<'static>>`.
pub type OwnedTestIndexerRequestView = ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::TestIndexerRequestView<'static>,
>;
impl ::connectrpc::Encodable<crate::messages::grooverr::v1::Indexer>
for crate::messages::grooverr::v1::__buffa::view::IndexerView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::messages::grooverr::v1::Indexer>
for ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::IndexerView<'static>,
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
impl ::connectrpc::Encodable<crate::messages::grooverr::v1::ListIndexersResponse>
for crate::messages::grooverr::v1::__buffa::view::ListIndexersResponseView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::messages::grooverr::v1::ListIndexersResponse>
for ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::ListIndexersResponseView<'static>,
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
impl ::connectrpc::Encodable<crate::messages::grooverr::v1::BatchUpdateIndexersResponse>
for crate::messages::grooverr::v1::__buffa::view::BatchUpdateIndexersResponseView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::messages::grooverr::v1::BatchUpdateIndexersResponse>
for ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::BatchUpdateIndexersResponseView<
        'static,
    >,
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
pub const INDEXER_SERVICE_SERVICE_NAME: &str = "grooverr.v1.IndexerService";
/// Static [`Spec`](::connectrpc::Spec) for the `GetIndexer` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const INDEXER_SERVICE_GET_INDEXER_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/grooverr.v1.IndexerService/GetIndexer",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::NoSideEffects);
/// Static [`Spec`](::connectrpc::Spec) for the `ListIndexers` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const INDEXER_SERVICE_LIST_INDEXERS_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/grooverr.v1.IndexerService/ListIndexers",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::NoSideEffects);
/// Static [`Spec`](::connectrpc::Spec) for the `UpdateIndexer` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const INDEXER_SERVICE_UPDATE_INDEXER_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/grooverr.v1.IndexerService/UpdateIndexer",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::Idempotent);
/// Static [`Spec`](::connectrpc::Spec) for the `BatchUpdateIndexers` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const INDEXER_SERVICE_BATCH_UPDATE_INDEXERS_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/grooverr.v1.IndexerService/BatchUpdateIndexers",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::Idempotent);
/// Static [`Spec`](::connectrpc::Spec) for the `RefreshIndexer` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const INDEXER_SERVICE_REFRESH_INDEXER_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/grooverr.v1.IndexerService/RefreshIndexer",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::Idempotent);
/// Static [`Spec`](::connectrpc::Spec) for the `TestIndexer` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const INDEXER_SERVICE_TEST_INDEXER_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/grooverr.v1.IndexerService/TestIndexer",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::Idempotent);
/// Set up the sites that the catalogue is made from: turn them on, say which comes first, and test them.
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
pub trait IndexerService: ::std::marker::Send + ::std::marker::Sync + 'static {
    /// Gets an indexer.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn get_indexer<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::messages::grooverr::v1::GetIndexerRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::messages::grooverr::v1::Indexer,
            > + ::std::marker::Send + use<'a, Self>,
        >,
    > + ::std::marker::Send;
    /// Lists indexers, by `priority` and then by name.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn list_indexers<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::messages::grooverr::v1::ListIndexersRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::messages::grooverr::v1::ListIndexersResponse,
            > + ::std::marker::Send + use<'a, Self>,
        >,
    > + ::std::marker::Send;
    /// Turns an indexer on or off, or sets its `priority`.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn update_indexer<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::messages::grooverr::v1::UpdateIndexerRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::messages::grooverr::v1::Indexer,
            > + ::std::marker::Send + use<'a, Self>,
        >,
    > + ::std::marker::Send;
    /// Changes many indexers as UpdateIndexer does, such as to put them in a new order: all or none. An error names each request
    /// that is wrong.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn batch_update_indexers<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::messages::grooverr::v1::BatchUpdateIndexersRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::messages::grooverr::v1::BatchUpdateIndexersResponse,
            > + ::std::marker::Send + use<'a, Self>,
        >,
    > + ::std::marker::Send;
    /// Asks a site again for what Grooverr has saved of it, such as its packs and their numbers. It answers at once, and the reading goes on
    /// in the background: the indexer is `UPDATING` until it is done. Without it, Grooverr reads them again after a day. A site that is `SUSPENDED` is asked
    /// at its `retry_time`. What was saved stays until then. For the plays of one person, call RefreshIndexerPlayer.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn refresh_indexer<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::messages::grooverr::v1::RefreshIndexerRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::messages::grooverr::v1::Indexer,
            > + ::std::marker::Send + use<'a, Self>,
        >,
    > + ::std::marker::Send;
    /// Checks now if a site works. It asks the site one time, also if it is off or
    /// suspended, and answers when it is done: `state` says if it works.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn test_indexer<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::messages::grooverr::v1::TestIndexerRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::messages::grooverr::v1::Indexer,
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
pub trait IndexerServiceExt: IndexerService {
    /// Register this service implementation with a Router.
    ///
    /// Takes ownership of the `Arc<Self>` and returns a new Router with
    /// this service's methods registered.
    fn register(
        self: ::std::sync::Arc<Self>,
        router: ::connectrpc::Router,
    ) -> ::connectrpc::Router;
}
impl<S: IndexerService> IndexerServiceExt for S {
    fn register(
        self: ::std::sync::Arc<Self>,
        router: ::connectrpc::Router,
    ) -> ::connectrpc::Router {
        router
            .route_view_idempotent(
                INDEXER_SERVICE_SERVICE_NAME,
                "GetIndexer",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::messages::grooverr::v1::__buffa::view::GetIndexerRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::messages::grooverr::v1::GetIndexerRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.get_indexer(ctx, sreq)
                                .await?
                                .encode::<crate::messages::grooverr::v1::Indexer>(format)
                        }
                    })
                },
            )
            .with_spec(INDEXER_SERVICE_GET_INDEXER_SPEC)
            .route_view_idempotent(
                INDEXER_SERVICE_SERVICE_NAME,
                "ListIndexers",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::messages::grooverr::v1::__buffa::view::ListIndexersRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::messages::grooverr::v1::ListIndexersRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.list_indexers(ctx, sreq)
                                .await?
                                .encode::<
                                    crate::messages::grooverr::v1::ListIndexersResponse,
                                >(format)
                        }
                    })
                },
            )
            .with_spec(INDEXER_SERVICE_LIST_INDEXERS_SPEC)
            .route_view(
                INDEXER_SERVICE_SERVICE_NAME,
                "UpdateIndexer",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::messages::grooverr::v1::__buffa::view::UpdateIndexerRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::messages::grooverr::v1::UpdateIndexerRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.update_indexer(ctx, sreq)
                                .await?
                                .encode::<crate::messages::grooverr::v1::Indexer>(format)
                        }
                    })
                },
            )
            .with_spec(INDEXER_SERVICE_UPDATE_INDEXER_SPEC)
            .route_view(
                INDEXER_SERVICE_SERVICE_NAME,
                "BatchUpdateIndexers",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::messages::grooverr::v1::__buffa::view::BatchUpdateIndexersRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::messages::grooverr::v1::BatchUpdateIndexersRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.batch_update_indexers(ctx, sreq)
                                .await?
                                .encode::<
                                    crate::messages::grooverr::v1::BatchUpdateIndexersResponse,
                                >(format)
                        }
                    })
                },
            )
            .with_spec(INDEXER_SERVICE_BATCH_UPDATE_INDEXERS_SPEC)
            .route_view(
                INDEXER_SERVICE_SERVICE_NAME,
                "RefreshIndexer",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::messages::grooverr::v1::__buffa::view::RefreshIndexerRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::messages::grooverr::v1::RefreshIndexerRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.refresh_indexer(ctx, sreq)
                                .await?
                                .encode::<crate::messages::grooverr::v1::Indexer>(format)
                        }
                    })
                },
            )
            .with_spec(INDEXER_SERVICE_REFRESH_INDEXER_SPEC)
            .route_view(
                INDEXER_SERVICE_SERVICE_NAME,
                "TestIndexer",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::messages::grooverr::v1::__buffa::view::TestIndexerRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::messages::grooverr::v1::TestIndexerRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.test_indexer(ctx, sreq)
                                .await?
                                .encode::<crate::messages::grooverr::v1::Indexer>(format)
                        }
                    })
                },
            )
            .with_spec(INDEXER_SERVICE_TEST_INDEXER_SPEC)
    }
}
/// Type-inference marker used by [`Router::add_service`](::connectrpc::Router::add_service).
#[doc(hidden)]
pub struct IndexerServiceRegisterMarker;
impl<S: IndexerService> ::connectrpc::ServiceRegister<IndexerServiceRegisterMarker>
for ::std::sync::Arc<S> {
    fn register_service(self, router: ::connectrpc::Router) -> ::connectrpc::Router {
        <S as IndexerServiceExt>::register(self, router)
    }
}
/// Monomorphic dispatcher for `IndexerService`.
///
/// Unlike `.register(Router)` which type-erases each method into an `Arc<dyn ErasedHandler>` stored in a `HashMap`, this struct dispatches via a compile-time `match` on method name: no vtable, no hash lookup.
///
/// # Example
///
/// ```rust,ignore
/// use connectrpc::ConnectRpcService;
///
/// let server = IndexerServiceServer::new(MyImpl);
/// let service = ConnectRpcService::new(server);
/// // hand `service` to axum/hyper as a fallback_service
/// ```
pub struct IndexerServiceServer<T> {
    inner: ::std::sync::Arc<T>,
}
impl<T: IndexerService> IndexerServiceServer<T> {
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
impl<T> ::std::clone::Clone for IndexerServiceServer<T> {
    fn clone(&self) -> Self {
        Self {
            inner: ::std::sync::Arc::clone(&self.inner),
        }
    }
}
impl<T: IndexerService> ::connectrpc::Dispatcher for IndexerServiceServer<T> {
    #[inline]
    fn lookup(
        &self,
        path: &str,
    ) -> ::std::option::Option<::connectrpc::dispatcher::codegen::MethodDescriptor> {
        let method = path.strip_prefix("grooverr.v1.IndexerService/")?;
        match method {
            "GetIndexer" => {
                ::std::option::Option::Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(true)
                        .with_spec(INDEXER_SERVICE_GET_INDEXER_SPEC),
                )
            }
            "ListIndexers" => {
                ::std::option::Option::Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(true)
                        .with_spec(INDEXER_SERVICE_LIST_INDEXERS_SPEC),
                )
            }
            "UpdateIndexer" => {
                ::std::option::Option::Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(false)
                        .with_spec(INDEXER_SERVICE_UPDATE_INDEXER_SPEC),
                )
            }
            "BatchUpdateIndexers" => {
                ::std::option::Option::Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(false)
                        .with_spec(INDEXER_SERVICE_BATCH_UPDATE_INDEXERS_SPEC),
                )
            }
            "RefreshIndexer" => {
                ::std::option::Option::Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(false)
                        .with_spec(INDEXER_SERVICE_REFRESH_INDEXER_SPEC),
                )
            }
            "TestIndexer" => {
                ::std::option::Option::Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(false)
                        .with_spec(INDEXER_SERVICE_TEST_INDEXER_SPEC),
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
            .strip_prefix("grooverr.v1.IndexerService/") else {
            return ::connectrpc::dispatcher::codegen::unimplemented_unary(path);
        };
        let _ = (&ctx, &request, &format);
        match method {
            "GetIndexer" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                ::std::boxed::Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::messages::grooverr::v1::GetIndexerRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::messages::grooverr::v1::__buffa::view::GetIndexerRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::messages::grooverr::v1::GetIndexerRequest,
                    >::from_parts(&req, &body);
                    svc.get_indexer(ctx, req)
                        .await?
                        .encode::<crate::messages::grooverr::v1::Indexer>(format)
                })
            }
            "ListIndexers" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                ::std::boxed::Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::messages::grooverr::v1::ListIndexersRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::messages::grooverr::v1::__buffa::view::ListIndexersRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::messages::grooverr::v1::ListIndexersRequest,
                    >::from_parts(&req, &body);
                    svc.list_indexers(ctx, req)
                        .await?
                        .encode::<
                            crate::messages::grooverr::v1::ListIndexersResponse,
                        >(format)
                })
            }
            "UpdateIndexer" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                ::std::boxed::Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::messages::grooverr::v1::UpdateIndexerRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::messages::grooverr::v1::__buffa::view::UpdateIndexerRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::messages::grooverr::v1::UpdateIndexerRequest,
                    >::from_parts(&req, &body);
                    svc.update_indexer(ctx, req)
                        .await?
                        .encode::<crate::messages::grooverr::v1::Indexer>(format)
                })
            }
            "BatchUpdateIndexers" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                ::std::boxed::Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::messages::grooverr::v1::BatchUpdateIndexersRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::messages::grooverr::v1::__buffa::view::BatchUpdateIndexersRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::messages::grooverr::v1::BatchUpdateIndexersRequest,
                    >::from_parts(&req, &body);
                    svc.batch_update_indexers(ctx, req)
                        .await?
                        .encode::<
                            crate::messages::grooverr::v1::BatchUpdateIndexersResponse,
                        >(format)
                })
            }
            "RefreshIndexer" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                ::std::boxed::Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::messages::grooverr::v1::RefreshIndexerRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::messages::grooverr::v1::__buffa::view::RefreshIndexerRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::messages::grooverr::v1::RefreshIndexerRequest,
                    >::from_parts(&req, &body);
                    svc.refresh_indexer(ctx, req)
                        .await?
                        .encode::<crate::messages::grooverr::v1::Indexer>(format)
                })
            }
            "TestIndexer" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                ::std::boxed::Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::messages::grooverr::v1::TestIndexerRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::messages::grooverr::v1::__buffa::view::TestIndexerRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::messages::grooverr::v1::TestIndexerRequest,
                    >::from_parts(&req, &body);
                    svc.test_indexer(ctx, req)
                        .await?
                        .encode::<crate::messages::grooverr::v1::Indexer>(format)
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
            .strip_prefix("grooverr.v1.IndexerService/") else {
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
            .strip_prefix("grooverr.v1.IndexerService/") else {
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
            .strip_prefix("grooverr.v1.IndexerService/") else {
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
/// let client = IndexerServiceClient::new(conn, config);
/// let response = client.get_indexer(request).await?;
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
/// let client = IndexerServiceClient::new(http, config);
/// let response = client.get_indexer(request).await?;
/// ```
///
/// # Working with the response
///
/// Unary calls return [`UnaryResponse<OwnedView<FooView>>`](::connectrpc::client::UnaryResponse).
/// [`view()`](::connectrpc::client::UnaryResponse::view) borrows the response
/// message, so field access is zero-copy:
///
/// ```rust,ignore
/// let resp = client.get_indexer(request).await?;
/// let name: &str = resp.view().name;  // borrow into the response buffer
/// ```
///
/// If you need the owned struct (e.g. to store or pass by value), use
/// [`into_owned()`](::connectrpc::client::UnaryResponse::into_owned):
///
/// ```rust,ignore
/// let owned = client.get_indexer(request).await?.into_owned();
/// ```
///
/// [`into_view()`](::connectrpc::client::UnaryResponse::into_view) keeps the
/// zero-copy decoded body (an `OwnedView`) without copying; field access on it
/// goes through `.reborrow()`. Streaming responses yield one
/// [`StreamMessage`](::connectrpc::StreamMessage) per received message from
/// `.message().await` — read fields zero-copy through the generated accessor
/// methods (`msg.name()`) or `.view()`, or convert with `.to_owned_message()`.
#[derive(Clone)]
pub struct IndexerServiceClient<T> {
    transport: T,
    config: ::connectrpc::client::ClientConfig,
}
impl<T> IndexerServiceClient<T>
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
    /// Call the GetIndexer RPC. Sends a request to /grooverr.v1.IndexerService/GetIndexer.
    pub async fn get_indexer(
        &self,
        request: crate::messages::grooverr::v1::GetIndexerRequest,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::IndexerView<'static>,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.get_indexer_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the GetIndexer RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn get_indexer_with_options(
        &self,
        request: crate::messages::grooverr::v1::GetIndexerRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::IndexerView<'static>,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                INDEXER_SERVICE_GET_INDEXER_SPEC
                    .with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
    /// Call the ListIndexers RPC. Sends a request to /grooverr.v1.IndexerService/ListIndexers.
    pub async fn list_indexers(
        &self,
        request: crate::messages::grooverr::v1::ListIndexersRequest,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::ListIndexersResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.list_indexers_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the ListIndexers RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn list_indexers_with_options(
        &self,
        request: crate::messages::grooverr::v1::ListIndexersRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::ListIndexersResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                INDEXER_SERVICE_LIST_INDEXERS_SPEC
                    .with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
    /// Call the UpdateIndexer RPC. Sends a request to /grooverr.v1.IndexerService/UpdateIndexer.
    pub async fn update_indexer(
        &self,
        request: crate::messages::grooverr::v1::UpdateIndexerRequest,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::IndexerView<'static>,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.update_indexer_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the UpdateIndexer RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn update_indexer_with_options(
        &self,
        request: crate::messages::grooverr::v1::UpdateIndexerRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::IndexerView<'static>,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                INDEXER_SERVICE_UPDATE_INDEXER_SPEC
                    .with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
    /// Call the BatchUpdateIndexers RPC. Sends a request to /grooverr.v1.IndexerService/BatchUpdateIndexers.
    pub async fn batch_update_indexers(
        &self,
        request: crate::messages::grooverr::v1::BatchUpdateIndexersRequest,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::BatchUpdateIndexersResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.batch_update_indexers_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the BatchUpdateIndexers RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn batch_update_indexers_with_options(
        &self,
        request: crate::messages::grooverr::v1::BatchUpdateIndexersRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::BatchUpdateIndexersResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                INDEXER_SERVICE_BATCH_UPDATE_INDEXERS_SPEC
                    .with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
    /// Call the RefreshIndexer RPC. Sends a request to /grooverr.v1.IndexerService/RefreshIndexer.
    pub async fn refresh_indexer(
        &self,
        request: crate::messages::grooverr::v1::RefreshIndexerRequest,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::IndexerView<'static>,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.refresh_indexer_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the RefreshIndexer RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn refresh_indexer_with_options(
        &self,
        request: crate::messages::grooverr::v1::RefreshIndexerRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::IndexerView<'static>,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                INDEXER_SERVICE_REFRESH_INDEXER_SPEC
                    .with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
    /// Call the TestIndexer RPC. Sends a request to /grooverr.v1.IndexerService/TestIndexer.
    pub async fn test_indexer(
        &self,
        request: crate::messages::grooverr::v1::TestIndexerRequest,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::IndexerView<'static>,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.test_indexer_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the TestIndexer RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn test_indexer_with_options(
        &self,
        request: crate::messages::grooverr::v1::TestIndexerRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::IndexerView<'static>,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                INDEXER_SERVICE_TEST_INDEXER_SPEC
                    .with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
}
