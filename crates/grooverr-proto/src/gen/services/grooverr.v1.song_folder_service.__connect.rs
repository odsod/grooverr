///Shorthand for `OwnedView<GetSongFolderRequestView<'static>>`.
pub type OwnedGetSongFolderRequestView = ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::GetSongFolderRequestView<'static>,
>;
///Shorthand for `OwnedView<SongFolderView<'static>>`.
pub type OwnedSongFolderView = ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::SongFolderView<'static>,
>;
///Shorthand for `OwnedView<ListSongFoldersRequestView<'static>>`.
pub type OwnedListSongFoldersRequestView = ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::ListSongFoldersRequestView<'static>,
>;
///Shorthand for `OwnedView<ListSongFoldersResponseView<'static>>`.
pub type OwnedListSongFoldersResponseView = ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::ListSongFoldersResponseView<'static>,
>;
///Shorthand for `OwnedView<DetectSongFoldersRequestView<'static>>`.
pub type OwnedDetectSongFoldersRequestView = ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::DetectSongFoldersRequestView<'static>,
>;
///Shorthand for `OwnedView<DetectSongFoldersResponseView<'static>>`.
pub type OwnedDetectSongFoldersResponseView = ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::DetectSongFoldersResponseView<'static>,
>;
///Shorthand for `OwnedView<CreateSongFolderRequestView<'static>>`.
pub type OwnedCreateSongFolderRequestView = ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::CreateSongFolderRequestView<'static>,
>;
///Shorthand for `OwnedView<UpdateSongFolderRequestView<'static>>`.
pub type OwnedUpdateSongFolderRequestView = ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::UpdateSongFolderRequestView<'static>,
>;
///Shorthand for `OwnedView<DeleteSongFolderRequestView<'static>>`.
pub type OwnedDeleteSongFolderRequestView = ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::DeleteSongFolderRequestView<'static>,
>;
///Shorthand for `OwnedView<RefreshSongFolderRequestView<'static>>`.
pub type OwnedRefreshSongFolderRequestView = ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::RefreshSongFolderRequestView<'static>,
>;
impl ::connectrpc::Encodable<crate::messages::grooverr::v1::SongFolder>
for crate::messages::grooverr::v1::__buffa::view::SongFolderView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::messages::grooverr::v1::SongFolder>
for ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::SongFolderView<'static>,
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
impl ::connectrpc::Encodable<crate::messages::grooverr::v1::ListSongFoldersResponse>
for crate::messages::grooverr::v1::__buffa::view::ListSongFoldersResponseView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::messages::grooverr::v1::ListSongFoldersResponse>
for ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::ListSongFoldersResponseView<'static>,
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
impl ::connectrpc::Encodable<crate::messages::grooverr::v1::DetectSongFoldersResponse>
for crate::messages::grooverr::v1::__buffa::view::DetectSongFoldersResponseView<'_> {
    fn encode(
        &self,
        codec: ::connectrpc::CodecFormat,
    ) -> ::std::result::Result<::buffa::bytes::Bytes, ::connectrpc::ConnectError> {
        ::connectrpc::__codegen::encode_view_body(self, codec)
    }
}
impl ::connectrpc::Encodable<crate::messages::grooverr::v1::DetectSongFoldersResponse>
for ::buffa::view::OwnedView<
    crate::messages::grooverr::v1::__buffa::view::DetectSongFoldersResponseView<'static>,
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
pub const SONG_FOLDER_SERVICE_SERVICE_NAME: &str = "grooverr.v1.SongFolderService";
/// Static [`Spec`](::connectrpc::Spec) for the `GetSongFolder` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const SONG_FOLDER_SERVICE_GET_SONG_FOLDER_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/grooverr.v1.SongFolderService/GetSongFolder",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::NoSideEffects);
/// Static [`Spec`](::connectrpc::Spec) for the `ListSongFolders` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const SONG_FOLDER_SERVICE_LIST_SONG_FOLDERS_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/grooverr.v1.SongFolderService/ListSongFolders",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::NoSideEffects);
/// Static [`Spec`](::connectrpc::Spec) for the `DetectSongFolders` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const SONG_FOLDER_SERVICE_DETECT_SONG_FOLDERS_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/grooverr.v1.SongFolderService/DetectSongFolders",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::NoSideEffects);
/// Static [`Spec`](::connectrpc::Spec) for the `CreateSongFolder` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const SONG_FOLDER_SERVICE_CREATE_SONG_FOLDER_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/grooverr.v1.SongFolderService/CreateSongFolder",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::Unknown);
/// Static [`Spec`](::connectrpc::Spec) for the `UpdateSongFolder` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const SONG_FOLDER_SERVICE_UPDATE_SONG_FOLDER_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/grooverr.v1.SongFolderService/UpdateSongFolder",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::Idempotent);
/// Static [`Spec`](::connectrpc::Spec) for the `DeleteSongFolder` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const SONG_FOLDER_SERVICE_DELETE_SONG_FOLDER_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/grooverr.v1.SongFolderService/DeleteSongFolder",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::Unknown);
/// Static [`Spec`](::connectrpc::Spec) for the `RefreshSongFolder` RPC, as seen by the server; the generated client passes it with [`origin`](::connectrpc::Spec::origin) `Client` (compare across sides with [`Spec::same_method`](::connectrpc::Spec::same_method)).
pub const SONG_FOLDER_SERVICE_REFRESH_SONG_FOLDER_SPEC: ::connectrpc::Spec = ::connectrpc::Spec::server(
        "/grooverr.v1.SongFolderService/RefreshSongFolder",
        ::connectrpc::StreamType::Unary,
    )
    .with_idempotency_level(::connectrpc::IdempotencyLevel::Idempotent);
/// Say where the packs are, in one directory or in several.
///
/// At the first start there is none. Call DetectSongFolders, show the person what it found, and call CreateSongFolder for those that they want.
/// The server sees only what is connected to it. In a container, that is what was mounted below the `data_directories` of the Library.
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
pub trait SongFolderService: ::std::marker::Send + ::std::marker::Sync + 'static {
    /// Gets a song folder: its state, its problems, and how much is in it.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn get_song_folder<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::messages::grooverr::v1::GetSongFolderRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::messages::grooverr::v1::SongFolder,
            > + ::std::marker::Send + use<'a, Self>,
        >,
    > + ::std::marker::Send;
    /// Lists the song folders, by `position`.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn list_song_folders<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::messages::grooverr::v1::ListSongFoldersRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::messages::grooverr::v1::ListSongFoldersResponse,
            > + ::std::marker::Send + use<'a, Self>,
        >,
    > + ::std::marker::Send;
    /// Looks for directories with packs in the `data_directories` of the Library, and two levels down. It adds none of them, and leaves out those
    /// that were added already.
    ///
    /// It finds the songs of any game, such as the `Songs` of ITGmania, StepMania or Etterna.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn detect_song_folders<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::messages::grooverr::v1::DetectSongFoldersRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::messages::grooverr::v1::DetectSongFoldersResponse,
            > + ::std::marker::Send + use<'a, Self>,
        >,
    > + ::std::marker::Send;
    /// Adds a directory with packs. It answers at once, and the songs are read in the background: see `state`. No file in it is changed. The directory can be
    /// empty, and is made if it is not there. To begin with no songs, leave `directory` out: then Grooverr makes one of its own.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn create_song_folder<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::messages::grooverr::v1::CreateSongFolderRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::messages::grooverr::v1::SongFolder,
            > + ::std::marker::Send + use<'a, Self>,
        >,
    > + ::std::marker::Send;
    /// Changes the name, the directory or the position. With another directory it is read again, such as after the songs moved to a new disk, and a pack
    /// with the same folder name keeps its path. A new directory fails with `BUSY` while a download writes in the old one.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn update_song_folder<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::messages::grooverr::v1::UpdateSongFolderRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::messages::grooverr::v1::SongFolder,
            > + ::std::marker::Send + use<'a, Self>,
        >,
    > + ::std::marker::Send;
    /// Takes a song folder out of Grooverr. Its packs and songs are not in the library any more, and no file is changed or deleted. To delete songs, use
    /// DeletePack. Hearts, plays and lists stay, and find their songs again if it is added later. Fails with `BUSY` while a download writes in it.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn delete_song_folder<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::messages::grooverr::v1::DeleteSongFolderRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                ::buffa_types::google::protobuf::Empty,
            > + ::std::marker::Send + use<'a, Self>,
        >,
    > + ::std::marker::Send;
    /// Looks for new and changed songs. The answer comes at once, with the state `UPDATING`: `pending_song_count` is the
    /// progress. Grooverr also does this by itself, so it is only needed if a change does not show, such as on a network
    /// disk, or after a correction of what made it `FAILED`. If it is at work already, nothing changes.
    ///
    /// `'a` lets the response body borrow from `&self` (e.g. server-resident state).
    ///
    /// `request` is borrowed from the request body and is valid for the
    /// duration of the call; message fields are read directly on it
    /// (zero-copy). The response cannot borrow from `request` — use
    /// `.to_owned_message()` (or copy the specific fields) for anything
    /// returned, stored, or moved into `tokio::spawn`.
    fn refresh_song_folder<'a>(
        &'a self,
        ctx: ::connectrpc::RequestContext,
        request: ::connectrpc::ServiceRequest<
            '_,
            crate::messages::grooverr::v1::RefreshSongFolderRequest,
        >,
    ) -> impl ::std::future::Future<
        Output = ::connectrpc::ServiceResult<
            impl ::connectrpc::Encodable<
                crate::messages::grooverr::v1::SongFolder,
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
pub trait SongFolderServiceExt: SongFolderService {
    /// Register this service implementation with a Router.
    ///
    /// Takes ownership of the `Arc<Self>` and returns a new Router with
    /// this service's methods registered.
    fn register(
        self: ::std::sync::Arc<Self>,
        router: ::connectrpc::Router,
    ) -> ::connectrpc::Router;
}
impl<S: SongFolderService> SongFolderServiceExt for S {
    fn register(
        self: ::std::sync::Arc<Self>,
        router: ::connectrpc::Router,
    ) -> ::connectrpc::Router {
        router
            .route_view_idempotent(
                SONG_FOLDER_SERVICE_SERVICE_NAME,
                "GetSongFolder",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::messages::grooverr::v1::__buffa::view::GetSongFolderRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::messages::grooverr::v1::GetSongFolderRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.get_song_folder(ctx, sreq)
                                .await?
                                .encode::<crate::messages::grooverr::v1::SongFolder>(format)
                        }
                    })
                },
            )
            .with_spec(SONG_FOLDER_SERVICE_GET_SONG_FOLDER_SPEC)
            .route_view_idempotent(
                SONG_FOLDER_SERVICE_SERVICE_NAME,
                "ListSongFolders",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::messages::grooverr::v1::__buffa::view::ListSongFoldersRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::messages::grooverr::v1::ListSongFoldersRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.list_song_folders(ctx, sreq)
                                .await?
                                .encode::<
                                    crate::messages::grooverr::v1::ListSongFoldersResponse,
                                >(format)
                        }
                    })
                },
            )
            .with_spec(SONG_FOLDER_SERVICE_LIST_SONG_FOLDERS_SPEC)
            .route_view_idempotent(
                SONG_FOLDER_SERVICE_SERVICE_NAME,
                "DetectSongFolders",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::messages::grooverr::v1::__buffa::view::DetectSongFoldersRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::messages::grooverr::v1::DetectSongFoldersRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.detect_song_folders(ctx, sreq)
                                .await?
                                .encode::<
                                    crate::messages::grooverr::v1::DetectSongFoldersResponse,
                                >(format)
                        }
                    })
                },
            )
            .with_spec(SONG_FOLDER_SERVICE_DETECT_SONG_FOLDERS_SPEC)
            .route_view(
                SONG_FOLDER_SERVICE_SERVICE_NAME,
                "CreateSongFolder",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::messages::grooverr::v1::__buffa::view::CreateSongFolderRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::messages::grooverr::v1::CreateSongFolderRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.create_song_folder(ctx, sreq)
                                .await?
                                .encode::<crate::messages::grooverr::v1::SongFolder>(format)
                        }
                    })
                },
            )
            .with_spec(SONG_FOLDER_SERVICE_CREATE_SONG_FOLDER_SPEC)
            .route_view(
                SONG_FOLDER_SERVICE_SERVICE_NAME,
                "UpdateSongFolder",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::messages::grooverr::v1::__buffa::view::UpdateSongFolderRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::messages::grooverr::v1::UpdateSongFolderRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.update_song_folder(ctx, sreq)
                                .await?
                                .encode::<crate::messages::grooverr::v1::SongFolder>(format)
                        }
                    })
                },
            )
            .with_spec(SONG_FOLDER_SERVICE_UPDATE_SONG_FOLDER_SPEC)
            .route_view(
                SONG_FOLDER_SERVICE_SERVICE_NAME,
                "DeleteSongFolder",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::messages::grooverr::v1::__buffa::view::DeleteSongFolderRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::messages::grooverr::v1::DeleteSongFolderRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.delete_song_folder(ctx, sreq)
                                .await?
                                .encode::<::buffa_types::google::protobuf::Empty>(format)
                        }
                    })
                },
            )
            .with_spec(SONG_FOLDER_SERVICE_DELETE_SONG_FOLDER_SPEC)
            .route_view(
                SONG_FOLDER_SERVICE_SERVICE_NAME,
                "RefreshSongFolder",
                {
                    let svc = ::std::sync::Arc::clone(&self);
                    ::connectrpc::view_handler_fn(move |
                        ctx,
                        req: ::buffa::view::OwnedView<
                            crate::messages::grooverr::v1::__buffa::view::RefreshSongFolderRequestView<
                                'static,
                            >,
                        >,
                        format|
                    {
                        let svc = ::std::sync::Arc::clone(&svc);
                        async move {
                            let sreq = ::connectrpc::ServiceRequest::<
                                crate::messages::grooverr::v1::RefreshSongFolderRequest,
                            >::from_parts(req.reborrow(), req.bytes());
                            svc.refresh_song_folder(ctx, sreq)
                                .await?
                                .encode::<crate::messages::grooverr::v1::SongFolder>(format)
                        }
                    })
                },
            )
            .with_spec(SONG_FOLDER_SERVICE_REFRESH_SONG_FOLDER_SPEC)
    }
}
/// Type-inference marker used by [`Router::add_service`](::connectrpc::Router::add_service).
#[doc(hidden)]
pub struct SongFolderServiceRegisterMarker;
impl<S: SongFolderService> ::connectrpc::ServiceRegister<SongFolderServiceRegisterMarker>
for ::std::sync::Arc<S> {
    fn register_service(self, router: ::connectrpc::Router) -> ::connectrpc::Router {
        <S as SongFolderServiceExt>::register(self, router)
    }
}
/// Monomorphic dispatcher for `SongFolderService`.
///
/// Unlike `.register(Router)` which type-erases each method into an `Arc<dyn ErasedHandler>` stored in a `HashMap`, this struct dispatches via a compile-time `match` on method name: no vtable, no hash lookup.
///
/// # Example
///
/// ```rust,ignore
/// use connectrpc::ConnectRpcService;
///
/// let server = SongFolderServiceServer::new(MyImpl);
/// let service = ConnectRpcService::new(server);
/// // hand `service` to axum/hyper as a fallback_service
/// ```
pub struct SongFolderServiceServer<T> {
    inner: ::std::sync::Arc<T>,
}
impl<T: SongFolderService> SongFolderServiceServer<T> {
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
impl<T> ::std::clone::Clone for SongFolderServiceServer<T> {
    fn clone(&self) -> Self {
        Self {
            inner: ::std::sync::Arc::clone(&self.inner),
        }
    }
}
impl<T: SongFolderService> ::connectrpc::Dispatcher for SongFolderServiceServer<T> {
    #[inline]
    fn lookup(
        &self,
        path: &str,
    ) -> ::std::option::Option<::connectrpc::dispatcher::codegen::MethodDescriptor> {
        let method = path.strip_prefix("grooverr.v1.SongFolderService/")?;
        match method {
            "GetSongFolder" => {
                ::std::option::Option::Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(true)
                        .with_spec(SONG_FOLDER_SERVICE_GET_SONG_FOLDER_SPEC),
                )
            }
            "ListSongFolders" => {
                ::std::option::Option::Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(true)
                        .with_spec(SONG_FOLDER_SERVICE_LIST_SONG_FOLDERS_SPEC),
                )
            }
            "DetectSongFolders" => {
                ::std::option::Option::Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(true)
                        .with_spec(SONG_FOLDER_SERVICE_DETECT_SONG_FOLDERS_SPEC),
                )
            }
            "CreateSongFolder" => {
                ::std::option::Option::Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(false)
                        .with_spec(SONG_FOLDER_SERVICE_CREATE_SONG_FOLDER_SPEC),
                )
            }
            "UpdateSongFolder" => {
                ::std::option::Option::Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(false)
                        .with_spec(SONG_FOLDER_SERVICE_UPDATE_SONG_FOLDER_SPEC),
                )
            }
            "DeleteSongFolder" => {
                ::std::option::Option::Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(false)
                        .with_spec(SONG_FOLDER_SERVICE_DELETE_SONG_FOLDER_SPEC),
                )
            }
            "RefreshSongFolder" => {
                ::std::option::Option::Some(
                    ::connectrpc::dispatcher::codegen::MethodDescriptor::unary(false)
                        .with_spec(SONG_FOLDER_SERVICE_REFRESH_SONG_FOLDER_SPEC),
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
            .strip_prefix("grooverr.v1.SongFolderService/") else {
            return ::connectrpc::dispatcher::codegen::unimplemented_unary(path);
        };
        let _ = (&ctx, &request, &format);
        match method {
            "GetSongFolder" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                ::std::boxed::Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::messages::grooverr::v1::GetSongFolderRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::messages::grooverr::v1::__buffa::view::GetSongFolderRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::messages::grooverr::v1::GetSongFolderRequest,
                    >::from_parts(&req, &body);
                    svc.get_song_folder(ctx, req)
                        .await?
                        .encode::<crate::messages::grooverr::v1::SongFolder>(format)
                })
            }
            "ListSongFolders" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                ::std::boxed::Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::messages::grooverr::v1::ListSongFoldersRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::messages::grooverr::v1::__buffa::view::ListSongFoldersRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::messages::grooverr::v1::ListSongFoldersRequest,
                    >::from_parts(&req, &body);
                    svc.list_song_folders(ctx, req)
                        .await?
                        .encode::<
                            crate::messages::grooverr::v1::ListSongFoldersResponse,
                        >(format)
                })
            }
            "DetectSongFolders" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                ::std::boxed::Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::messages::grooverr::v1::DetectSongFoldersRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::messages::grooverr::v1::__buffa::view::DetectSongFoldersRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::messages::grooverr::v1::DetectSongFoldersRequest,
                    >::from_parts(&req, &body);
                    svc.detect_song_folders(ctx, req)
                        .await?
                        .encode::<
                            crate::messages::grooverr::v1::DetectSongFoldersResponse,
                        >(format)
                })
            }
            "CreateSongFolder" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                ::std::boxed::Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::messages::grooverr::v1::CreateSongFolderRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::messages::grooverr::v1::__buffa::view::CreateSongFolderRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::messages::grooverr::v1::CreateSongFolderRequest,
                    >::from_parts(&req, &body);
                    svc.create_song_folder(ctx, req)
                        .await?
                        .encode::<crate::messages::grooverr::v1::SongFolder>(format)
                })
            }
            "UpdateSongFolder" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                ::std::boxed::Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::messages::grooverr::v1::UpdateSongFolderRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::messages::grooverr::v1::__buffa::view::UpdateSongFolderRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::messages::grooverr::v1::UpdateSongFolderRequest,
                    >::from_parts(&req, &body);
                    svc.update_song_folder(ctx, req)
                        .await?
                        .encode::<crate::messages::grooverr::v1::SongFolder>(format)
                })
            }
            "DeleteSongFolder" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                ::std::boxed::Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::messages::grooverr::v1::DeleteSongFolderRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::messages::grooverr::v1::__buffa::view::DeleteSongFolderRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::messages::grooverr::v1::DeleteSongFolderRequest,
                    >::from_parts(&req, &body);
                    svc.delete_song_folder(ctx, req)
                        .await?
                        .encode::<::buffa_types::google::protobuf::Empty>(format)
                })
            }
            "RefreshSongFolder" => {
                let svc = ::std::sync::Arc::clone(&self.inner);
                ::std::boxed::Box::pin(async move {
                    let body = ::connectrpc::dispatcher::codegen::request_proto_bytes::<
                        crate::messages::grooverr::v1::RefreshSongFolderRequest,
                    >(request.encoded()?, format)?;
                    let req: crate::messages::grooverr::v1::__buffa::view::RefreshSongFolderRequestView<
                        '_,
                    > = ::connectrpc::dispatcher::codegen::decode_borrowed_request_view(
                        &body,
                        ctx.decode_options(),
                    )?;
                    let req = ::connectrpc::ServiceRequest::<
                        crate::messages::grooverr::v1::RefreshSongFolderRequest,
                    >::from_parts(&req, &body);
                    svc.refresh_song_folder(ctx, req)
                        .await?
                        .encode::<crate::messages::grooverr::v1::SongFolder>(format)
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
            .strip_prefix("grooverr.v1.SongFolderService/") else {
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
            .strip_prefix("grooverr.v1.SongFolderService/") else {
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
            .strip_prefix("grooverr.v1.SongFolderService/") else {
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
/// let client = SongFolderServiceClient::new(conn, config);
/// let response = client.get_song_folder(request).await?;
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
/// let client = SongFolderServiceClient::new(http, config);
/// let response = client.get_song_folder(request).await?;
/// ```
///
/// # Working with the response
///
/// Unary calls return [`UnaryResponse<OwnedView<FooView>>`](::connectrpc::client::UnaryResponse).
/// [`view()`](::connectrpc::client::UnaryResponse::view) borrows the response
/// message, so field access is zero-copy:
///
/// ```rust,ignore
/// let resp = client.get_song_folder(request).await?;
/// let name: &str = resp.view().name;  // borrow into the response buffer
/// ```
///
/// If you need the owned struct (e.g. to store or pass by value), use
/// [`into_owned()`](::connectrpc::client::UnaryResponse::into_owned):
///
/// ```rust,ignore
/// let owned = client.get_song_folder(request).await?.into_owned();
/// ```
///
/// [`into_view()`](::connectrpc::client::UnaryResponse::into_view) keeps the
/// zero-copy decoded body (an `OwnedView`) without copying; field access on it
/// goes through `.reborrow()`. Streaming responses yield one
/// [`StreamMessage`](::connectrpc::StreamMessage) per received message from
/// `.message().await` — read fields zero-copy through the generated accessor
/// methods (`msg.name()`) or `.view()`, or convert with `.to_owned_message()`.
#[derive(Clone)]
pub struct SongFolderServiceClient<T> {
    transport: T,
    config: ::connectrpc::client::ClientConfig,
}
impl<T> SongFolderServiceClient<T>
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
    /// Call the GetSongFolder RPC. Sends a request to /grooverr.v1.SongFolderService/GetSongFolder.
    pub async fn get_song_folder(
        &self,
        request: crate::messages::grooverr::v1::GetSongFolderRequest,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::SongFolderView<'static>,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.get_song_folder_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the GetSongFolder RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn get_song_folder_with_options(
        &self,
        request: crate::messages::grooverr::v1::GetSongFolderRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::SongFolderView<'static>,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                SONG_FOLDER_SERVICE_GET_SONG_FOLDER_SPEC
                    .with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
    /// Call the ListSongFolders RPC. Sends a request to /grooverr.v1.SongFolderService/ListSongFolders.
    pub async fn list_song_folders(
        &self,
        request: crate::messages::grooverr::v1::ListSongFoldersRequest,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::ListSongFoldersResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.list_song_folders_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the ListSongFolders RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn list_song_folders_with_options(
        &self,
        request: crate::messages::grooverr::v1::ListSongFoldersRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::ListSongFoldersResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                SONG_FOLDER_SERVICE_LIST_SONG_FOLDERS_SPEC
                    .with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
    /// Call the DetectSongFolders RPC. Sends a request to /grooverr.v1.SongFolderService/DetectSongFolders.
    pub async fn detect_song_folders(
        &self,
        request: crate::messages::grooverr::v1::DetectSongFoldersRequest,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::DetectSongFoldersResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.detect_song_folders_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the DetectSongFolders RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn detect_song_folders_with_options(
        &self,
        request: crate::messages::grooverr::v1::DetectSongFoldersRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::DetectSongFoldersResponseView<
                    'static,
                >,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                SONG_FOLDER_SERVICE_DETECT_SONG_FOLDERS_SPEC
                    .with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
    /// Call the CreateSongFolder RPC. Sends a request to /grooverr.v1.SongFolderService/CreateSongFolder.
    pub async fn create_song_folder(
        &self,
        request: crate::messages::grooverr::v1::CreateSongFolderRequest,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::SongFolderView<'static>,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.create_song_folder_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the CreateSongFolder RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn create_song_folder_with_options(
        &self,
        request: crate::messages::grooverr::v1::CreateSongFolderRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::SongFolderView<'static>,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                SONG_FOLDER_SERVICE_CREATE_SONG_FOLDER_SPEC
                    .with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
    /// Call the UpdateSongFolder RPC. Sends a request to /grooverr.v1.SongFolderService/UpdateSongFolder.
    pub async fn update_song_folder(
        &self,
        request: crate::messages::grooverr::v1::UpdateSongFolderRequest,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::SongFolderView<'static>,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.update_song_folder_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the UpdateSongFolder RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn update_song_folder_with_options(
        &self,
        request: crate::messages::grooverr::v1::UpdateSongFolderRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::SongFolderView<'static>,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                SONG_FOLDER_SERVICE_UPDATE_SONG_FOLDER_SPEC
                    .with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
    /// Call the DeleteSongFolder RPC. Sends a request to /grooverr.v1.SongFolderService/DeleteSongFolder.
    pub async fn delete_song_folder(
        &self,
        request: crate::messages::grooverr::v1::DeleteSongFolderRequest,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                ::buffa_types::google::protobuf::__buffa::view::EmptyView<'static>,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.delete_song_folder_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the DeleteSongFolder RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn delete_song_folder_with_options(
        &self,
        request: crate::messages::grooverr::v1::DeleteSongFolderRequest,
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
                SONG_FOLDER_SERVICE_DELETE_SONG_FOLDER_SPEC
                    .with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
    /// Call the RefreshSongFolder RPC. Sends a request to /grooverr.v1.SongFolderService/RefreshSongFolder.
    pub async fn refresh_song_folder(
        &self,
        request: crate::messages::grooverr::v1::RefreshSongFolderRequest,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::SongFolderView<'static>,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        self.refresh_song_folder_with_options(
                request,
                ::connectrpc::client::CallOptions::default(),
            )
            .await
    }
    /// Call the RefreshSongFolder RPC with explicit per-call options. Options override [`ClientConfig`](::connectrpc::client::ClientConfig) defaults.
    pub async fn refresh_song_folder_with_options(
        &self,
        request: crate::messages::grooverr::v1::RefreshSongFolderRequest,
        options: ::connectrpc::client::CallOptions,
    ) -> ::std::result::Result<
        ::connectrpc::client::UnaryResponse<
            ::buffa::view::OwnedView<
                crate::messages::grooverr::v1::__buffa::view::SongFolderView<'static>,
            >,
        >,
        ::connectrpc::ConnectError,
    > {
        ::connectrpc::client::call_unary(
                &self.transport,
                &self.config,
                SONG_FOLDER_SERVICE_REFRESH_SONG_FOLDER_SPEC
                    .with_origin(::connectrpc::SpecOrigin::Client),
                request,
                options,
            )
            .await
    }
}
