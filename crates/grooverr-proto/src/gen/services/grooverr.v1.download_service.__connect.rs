///Shorthand for `OwnedView<GetDownloadRequestView<'static>>`.
pub type OwnedGetDownloadRequestView = ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::GetDownloadRequestView<'static>,
>;
///Shorthand for `OwnedView<DownloadView<'static>>`.
pub type OwnedDownloadView = ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::DownloadView<'static>,
>;
///Shorthand for `OwnedView<ListDownloadsRequestView<'static>>`.
pub type OwnedListDownloadsRequestView = ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::ListDownloadsRequestView<'static>,
>;
///Shorthand for `OwnedView<ListDownloadsResponseView<'static>>`.
pub type OwnedListDownloadsResponseView = ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::ListDownloadsResponseView<'static>,
>;
///Shorthand for `OwnedView<CreateDownloadRequestView<'static>>`.
pub type OwnedCreateDownloadRequestView = ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::CreateDownloadRequestView<'static>,
>;
///Shorthand for `OwnedView<BatchCreateDownloadsRequestView<'static>>`.
pub type OwnedBatchCreateDownloadsRequestView = ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::BatchCreateDownloadsRequestView<
        'static,
    >,
>;
///Shorthand for `OwnedView<BatchCreateDownloadsResponseView<'static>>`.
pub type OwnedBatchCreateDownloadsResponseView = ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::BatchCreateDownloadsResponseView<
        'static,
    >,
>;
///Shorthand for `OwnedView<RetryDownloadRequestView<'static>>`.
pub type OwnedRetryDownloadRequestView = ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::RetryDownloadRequestView<'static>,
>;
///Shorthand for `OwnedView<DeleteDownloadRequestView<'static>>`.
pub type OwnedDeleteDownloadRequestView = ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::DeleteDownloadRequestView<'static>,
>;
impl ::connectrpc::Encodable<crate::messages::grooverr::v1::Download>
for crate::messages::grooverr::v1::__buffa::view::DownloadView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::messages::grooverr::v1::Download>
for ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::DownloadView<'static>,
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
impl ::connectrpc::Encodable<crate::messages::grooverr::v1::ListDownloadsResponse>
for crate::messages::grooverr::v1::__buffa::view::ListDownloadsResponseView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::messages::grooverr::v1::ListDownloadsResponse>
for ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::ListDownloadsResponseView<'static>,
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
impl ::connectrpc::Encodable<crate::messages::grooverr::v1::BatchCreateDownloadsResponse>
for crate::messages::grooverr::v1::__buffa::view::BatchCreateDownloadsResponseView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::messages::grooverr::v1::BatchCreateDownloadsResponse>
for ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::BatchCreateDownloadsResponseView<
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
pub const DOWNLOAD_SERVICE_SERVICE_NAME: &str = "grooverr.v1.DownloadService";
/// Static [`Spec`](::connectrpc::Spec) for the `GetDownload` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const DOWNLOAD_SERVICE_GET_DOWNLOAD_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/grooverr.v1.DownloadService/GetDownload",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::NoSideEffects);
/// Static [`Spec`](::connectrpc::Spec) for the `ListDownloads` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const DOWNLOAD_SERVICE_LIST_DOWNLOADS_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/grooverr.v1.DownloadService/ListDownloads",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::NoSideEffects);
/// Static [`Spec`](::connectrpc::Spec) for the `CreateDownload` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const DOWNLOAD_SERVICE_CREATE_DOWNLOAD_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/grooverr.v1.DownloadService/CreateDownload",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::Unknown);
/// Static [`Spec`](::connectrpc::Spec) for the `BatchCreateDownloads` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const DOWNLOAD_SERVICE_BATCH_CREATE_DOWNLOADS_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/grooverr.v1.DownloadService/BatchCreateDownloads",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::Unknown);
/// Static [`Spec`](::connectrpc::Spec) for the `RetryDownload` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const DOWNLOAD_SERVICE_RETRY_DOWNLOAD_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/grooverr.v1.DownloadService/RetryDownload",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::Idempotent);
/// Static [`Spec`](::connectrpc::Spec) for the `DeleteDownload` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const DOWNLOAD_SERVICE_DELETE_DOWNLOAD_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/grooverr.v1.DownloadService/DeleteDownload",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::Unknown);
/// Get packs and songs into the library, from a release, a link or an upload, and follow the progress.
///
/// To upload an archive, send it as the body of `POST /uploads/{file_name}?song_folder=song-folders/...`, with the key or cookie of a
/// call. The answer is the Download, as in GetDownload. Needs Editor.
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
pub trait DownloadService: ::std::marker::Send + ::std::marker::Sync + 'static {
    /// Gets a download, with its progress.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn get_download<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::messages::grooverr::v1::GetDownloadRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::messages::grooverr::v1::Download,
            > + ::std::marker::Send + use<'a, Self>,
        >,
    > + ::std::marker::Send;
    /// Finds downloads, such as those still at work. The newest are first.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn list_downloads<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::messages::grooverr::v1::ListDownloadsRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::messages::grooverr::v1::ListDownloadsResponse,
            > + ::std::marker::Send + use<'a, Self>,
        >,
    > + ::std::marker::Send;
    /// Gets a pack or a song into the library, from a release or a link. The answer comes at once, with the state
    /// `PENDING`: call GetDownload every 2 s for the progress. If the same is on its way to that song folder already, the answer is that
    /// download, and nothing is made. Songs that the library has already stay as they are. Fails
    /// with `READ_ONLY` if the song folder is read-only.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn create_download<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::messages::grooverr::v1::CreateDownloadRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::messages::grooverr::v1::Download,
            > + ::std::marker::Send + use<'a, Self>,
        >,
    > + ::std::marker::Send;
    /// Gets many packs or songs into the library as CreateDownload does, such as all packs of an event: all are in the list, or
    /// none. An error names each request that is wrong. After that, each download goes its own way, and one that fails stops no
    /// other.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn batch_create_downloads<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::messages::grooverr::v1::BatchCreateDownloadsRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::messages::grooverr::v1::BatchCreateDownloadsResponse,
            > + ::std::marker::Send + use<'a, Self>,
        >,
    > + ::std::marker::Send;
    /// Starts a download again that has `FAILED`, to the same song folder. In any other state nothing changes.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn retry_download<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::messages::grooverr::v1::RetryDownloadRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::messages::grooverr::v1::Download,
            > + ::std::marker::Send + use<'a, Self>,
        >,
    > + ::std::marker::Send;
    /// Deletes a download from the list, and stops it if it is at work. Songs that are in the library stay.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn delete_download<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::messages::grooverr::v1::DeleteDownloadRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                ::buffa_types::google::protobuf::Empty,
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
pub trait DownloadServiceExt: DownloadService {
    /// Register this service implementation with a Router.
    ///
    /// Takes ownership of the `Arc<Self>` and returns a new Router with
    /// this service's methods registered.
    fn register(
        self: ::std::sync::Arc<Self>,
        router: ::connectrpc::Router,
    ) -> ::connectrpc::Router;
}
impl<S: DownloadService> DownloadServiceExt for S {
    fn register(
        self: ::std::sync::Arc<Self>,
        router: ::connectrpc::Router,
    ) -> ::connectrpc::Router {
        router
            .route_view_idempotent(
                DOWNLOAD_SERVICE_SERVICE_NAME,
                "GetDownload",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::messages::grooverr::v1::__buffa::view::GetDownloadRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::messages::grooverr::v1::GetDownloadRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.get_download(ctx, sreq)
                                .await?
                                .encode::<crate::messages::grooverr::v1::Download>(format)
                        }
                    })
                },
            )
            .with_spec(DOWNLOAD_SERVICE_GET_DOWNLOAD_SPEC)
            .route_view_idempotent(
                DOWNLOAD_SERVICE_SERVICE_NAME,
                "ListDownloads",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::messages::grooverr::v1::__buffa::view::ListDownloadsRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::messages::grooverr::v1::ListDownloadsRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.list_downloads(ctx, sreq)
                                .await?
                                .encode::<
                                    crate::messages::grooverr::v1::ListDownloadsResponse,
                                >(format)
                        }
                    })
                },
            )
            .with_spec(DOWNLOAD_SERVICE_LIST_DOWNLOADS_SPEC)
            .route_view(
                DOWNLOAD_SERVICE_SERVICE_NAME,
                "CreateDownload",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::messages::grooverr::v1::__buffa::view::CreateDownloadRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::messages::grooverr::v1::CreateDownloadRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.create_download(ctx, sreq)
                                .await?
                                .encode::<crate::messages::grooverr::v1::Download>(format)
                        }
                    })
                },
            )
            .with_spec(DOWNLOAD_SERVICE_CREATE_DOWNLOAD_SPEC)
            .route_view(
                DOWNLOAD_SERVICE_SERVICE_NAME,
                "BatchCreateDownloads",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::messages::grooverr::v1::__buffa::view::BatchCreateDownloadsRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::messages::grooverr::v1::BatchCreateDownloadsRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.batch_create_downloads(ctx, sreq)
                                .await?
                                .encode::<
                                    crate::messages::grooverr::v1::BatchCreateDownloadsResponse,
                                >(format)
                        }
                    })
                },
            )
            .with_spec(DOWNLOAD_SERVICE_BATCH_CREATE_DOWNLOADS_SPEC)
            .route_view(
                DOWNLOAD_SERVICE_SERVICE_NAME,
                "RetryDownload",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::messages::grooverr::v1::__buffa::view::RetryDownloadRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::messages::grooverr::v1::RetryDownloadRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.retry_download(ctx, sreq)
                                .await?
                                .encode::<crate::messages::grooverr::v1::Download>(format)
                        }
                    })
                },
            )
            .with_spec(DOWNLOAD_SERVICE_RETRY_DOWNLOAD_SPEC)
            .route_view(
                DOWNLOAD_SERVICE_SERVICE_NAME,
                "DeleteDownload",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::messages::grooverr::v1::__buffa::view::DeleteDownloadRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::messages::grooverr::v1::DeleteDownloadRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.delete_download(ctx, sreq)
                                .await?
                                .encode::<::buffa_types::google::protobuf::Empty>(format)
                        }
                    })
                },
            )
            .with_spec(DOWNLOAD_SERVICE_DELETE_DOWNLOAD_SPEC)
    }
}
/// Type-inference marker used by [`Router::add_service`](::connectrpc::Router::add_service).
#[doc(hidden)]
pub struct DownloadServiceRegisterMarker;
impl<S: DownloadService> ::connectrpc::ServiceRegister<DownloadServiceRegisterMarker>
for ::std::sync::Arc<S> {
    fn register_service(self, router: ::connectrpc::Router) -> ::connectrpc::Router {
        <S as DownloadServiceExt>::register(self, router)
    }
}
/// Monomorphic dispatcher for `DownloadService`.
///
/// Unlike `.register(Router)` which type-erases each method into an `Arc<dyn ErasedHandler>` stored in a `HashMap`, this struct dispatches via a compile-time `match` on method name: no vtable, no hash lookup.
///
/// # Example
///
/// ```rust,ignore
/// use connectrpc::ConnectRpcService;
///
/// let server = DownloadServiceServer::new(MyImpl);
/// let service = ConnectRpcService::new(server);
/// // hand `service` to axum/hyper as a fallback_service
/// ```
pub struct DownloadServiceServer<T> {
    inner: ::std::sync::Arc<T>,
}
impl<T: DownloadService> DownloadServiceServer<T> {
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
impl<T> ::std::clone::Clone for DownloadServiceServer<T> {
    fn clone(&self) -> Self {
        Self {
            inner: ::std::sync::Arc::clone(&self.inner),
        }
    }
}
impl<T: DownloadService> ::connectrpc::Dispatcher for DownloadServiceServer<T> {
    #[inline]
    fn lookup(
        &self,
        path: &str,
    ) -> ::std::option::Option<::connectrpc::dispatcher::codegen::MethodDescriptor> {
        let method = path.strip_prefix("grooverr.v1.DownloadService/")?;
        match method {
            "GetDownload" => {
                ::std::option::Option::Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(true)
                        .with_spec(DOWNLOAD_SERVICE_GET_DOWNLOAD_SPEC),
                )
            }
            "ListDownloads" => {
                ::std::option::Option::Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(true)
                        .with_spec(DOWNLOAD_SERVICE_LIST_DOWNLOADS_SPEC),
                )
            }
            "CreateDownload" => {
                ::std::option::Option::Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(false)
                        .with_spec(DOWNLOAD_SERVICE_CREATE_DOWNLOAD_SPEC),
                )
            }
            "BatchCreateDownloads" => {
                ::std::option::Option::Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(false)
                        .with_spec(DOWNLOAD_SERVICE_BATCH_CREATE_DOWNLOADS_SPEC),
                )
            }
            "RetryDownload" => {
                ::std::option::Option::Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(false)
                        .with_spec(DOWNLOAD_SERVICE_RETRY_DOWNLOAD_SPEC),
                )
            }
            "DeleteDownload" => {
                ::std::option::Option::Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(false)
                        .with_spec(DOWNLOAD_SERVICE_DELETE_DOWNLOAD_SPEC),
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
            .strip_prefix("grooverr.v1.DownloadService/") else {
            return ::connectrpc::dispatcher::codegen::unimplemented_unary(path);
        };
        let _ = (&ctx, &request, &format);
        match method {
            "GetDownload" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                ::std::boxed::Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::messages::grooverr::v1::GetDownloadRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::messages::grooverr::v1::__buffa::view::GetDownloadRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::messages::grooverr::v1::GetDownloadRequest,
                    >::from_parts(&req, &body);
                    svc.get_download(ctx, req)
                        .await?
                        .encode::<crate::messages::grooverr::v1::Download>(format)
                })
            }
            "ListDownloads" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                ::std::boxed::Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::messages::grooverr::v1::ListDownloadsRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::messages::grooverr::v1::__buffa::view::ListDownloadsRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::messages::grooverr::v1::ListDownloadsRequest,
                    >::from_parts(&req, &body);
                    svc.list_downloads(ctx, req)
                        .await?
                        .encode::<
                            crate::messages::grooverr::v1::ListDownloadsResponse,
                        >(format)
                })
            }
            "CreateDownload" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                ::std::boxed::Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::messages::grooverr::v1::CreateDownloadRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::messages::grooverr::v1::__buffa::view::CreateDownloadRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::messages::grooverr::v1::CreateDownloadRequest,
                    >::from_parts(&req, &body);
                    svc.create_download(ctx, req)
                        .await?
                        .encode::<crate::messages::grooverr::v1::Download>(format)
                })
            }
            "BatchCreateDownloads" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                ::std::boxed::Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::messages::grooverr::v1::BatchCreateDownloadsRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::messages::grooverr::v1::__buffa::view::BatchCreateDownloadsRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::messages::grooverr::v1::BatchCreateDownloadsRequest,
                    >::from_parts(&req, &body);
                    svc.batch_create_downloads(ctx, req)
                        .await?
                        .encode::<
                            crate::messages::grooverr::v1::BatchCreateDownloadsResponse,
                        >(format)
                })
            }
            "RetryDownload" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                ::std::boxed::Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::messages::grooverr::v1::RetryDownloadRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::messages::grooverr::v1::__buffa::view::RetryDownloadRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::messages::grooverr::v1::RetryDownloadRequest,
                    >::from_parts(&req, &body);
                    svc.retry_download(ctx, req)
                        .await?
                        .encode::<crate::messages::grooverr::v1::Download>(format)
                })
            }
            "DeleteDownload" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                ::std::boxed::Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::messages::grooverr::v1::DeleteDownloadRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::messages::grooverr::v1::__buffa::view::DeleteDownloadRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::messages::grooverr::v1::DeleteDownloadRequest,
                    >::from_parts(&req, &body);
                    svc.delete_download(ctx, req)
                        .await?
                        .encode::<::buffa_types::google::protobuf::Empty>(format)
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
            .strip_prefix("grooverr.v1.DownloadService/") else {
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
            .strip_prefix("grooverr.v1.DownloadService/") else {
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
            .strip_prefix("grooverr.v1.DownloadService/") else {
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
/// let client = DownloadServiceClient::new(conn, config);
/// let response = client.get_download(request).await?;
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
/// let client = DownloadServiceClient::new(http, config);
/// let response = client.get_download(request).await?;
/// ```
///
/// # Working with the response
///
/// Unary calls return [`UnaryResponse<OwnedView<FooView>>`](::connectrpc::client::UnaryResponse).
/// [`view()`](::connectrpc::client::UnaryResponse::view) borrows the response
/// message, so field access is zero-copy:
///
/// ```rust,ignore
/// let resp = client.get_download(request).await?;
/// let name: &str = resp.view().name;  // borrow into the response buffer
/// ```
///
/// If you need the owned struct (e.g. to store or pass by value), use
/// [`into_owned()`](::connectrpc::client::UnaryResponse::into_owned):
///
/// ```rust,ignore
/// let owned = client.get_download(request).await?.into_owned();
/// ```
///
/// [`into_view()`](::connectrpc::client::UnaryResponse::into_view) keeps the
/// zero-copy decoded body (an `OwnedView`) without copying; field access on it
/// goes through `.reborrow()`. Streaming responses yield one
/// [`StreamMessage`](::connectrpc::StreamMessage) per received message from
/// `.message().await` — read fields zero-copy through the generated accessor
/// methods (`msg.name()`) or `.view()`, or convert with `.to_owned_message()`.
#[derive(Clone)]
pub struct DownloadServiceClient<T> {
    transport: T,
    config: ::connectrpc::client::ClientConfig,
}
impl<T> DownloadServiceClient<T>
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
    /// Call the GetDownload RPC. Sends a request to /grooverr.v1.DownloadService/GetDownload.
    pub async fn get_download(
        &self,
        request: crate::messages::grooverr::v1::GetDownloadRequest,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::DownloadView<'static>,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.get_download_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the GetDownload RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn get_download_with_options(
        &self,
        request: crate::messages::grooverr::v1::GetDownloadRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::DownloadView<'static>,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                DOWNLOAD_SERVICE_GET_DOWNLOAD_SPEC
                    .with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
    /// Call the ListDownloads RPC. Sends a request to /grooverr.v1.DownloadService/ListDownloads.
    pub async fn list_downloads(
        &self,
        request: crate::messages::grooverr::v1::ListDownloadsRequest,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::ListDownloadsResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.list_downloads_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the ListDownloads RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn list_downloads_with_options(
        &self,
        request: crate::messages::grooverr::v1::ListDownloadsRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::ListDownloadsResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                DOWNLOAD_SERVICE_LIST_DOWNLOADS_SPEC
                    .with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
    /// Call the CreateDownload RPC. Sends a request to /grooverr.v1.DownloadService/CreateDownload.
    pub async fn create_download(
        &self,
        request: crate::messages::grooverr::v1::CreateDownloadRequest,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::DownloadView<'static>,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.create_download_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the CreateDownload RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn create_download_with_options(
        &self,
        request: crate::messages::grooverr::v1::CreateDownloadRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::DownloadView<'static>,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                DOWNLOAD_SERVICE_CREATE_DOWNLOAD_SPEC
                    .with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
    /// Call the BatchCreateDownloads RPC. Sends a request to /grooverr.v1.DownloadService/BatchCreateDownloads.
    pub async fn batch_create_downloads(
        &self,
        request: crate::messages::grooverr::v1::BatchCreateDownloadsRequest,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::BatchCreateDownloadsResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.batch_create_downloads_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the BatchCreateDownloads RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn batch_create_downloads_with_options(
        &self,
        request: crate::messages::grooverr::v1::BatchCreateDownloadsRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::BatchCreateDownloadsResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                DOWNLOAD_SERVICE_BATCH_CREATE_DOWNLOADS_SPEC
                    .with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
    /// Call the RetryDownload RPC. Sends a request to /grooverr.v1.DownloadService/RetryDownload.
    pub async fn retry_download(
        &self,
        request: crate::messages::grooverr::v1::RetryDownloadRequest,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::DownloadView<'static>,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.retry_download_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the RetryDownload RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn retry_download_with_options(
        &self,
        request: crate::messages::grooverr::v1::RetryDownloadRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::DownloadView<'static>,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                DOWNLOAD_SERVICE_RETRY_DOWNLOAD_SPEC
                    .with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
    /// Call the DeleteDownload RPC. Sends a request to /grooverr.v1.DownloadService/DeleteDownload.
    pub async fn delete_download(
        &self,
        request: crate::messages::grooverr::v1::DeleteDownloadRequest,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                ::buffa_types::google::protobuf::__buffa::view::EmptyView<'static>,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.delete_download_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the DeleteDownload RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn delete_download_with_options(
        &self,
        request: crate::messages::grooverr::v1::DeleteDownloadRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                ::buffa_types::google::protobuf::__buffa::view::EmptyView<'static>,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                DOWNLOAD_SERVICE_DELETE_DOWNLOAD_SPEC
                    .with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
}
