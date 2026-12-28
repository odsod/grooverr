//! `DownloadService`. It is not built yet.

use buffa_types::google::protobuf::Empty;
use connectrpc::{RequestContext, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    CreateDownloadRequest, DeleteDownloadRequest, Download, DownloadService, GetDownloadRequest,
    ListDownloadsRequest, ListDownloadsResponse, RetryDownloadRequest,
};

use crate::{app::App, server::error};

#[expect(
    clippy::unused_async_trait_impl,
    reason = "the methods are not built yet"
)]
#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
impl DownloadService for App {
    async fn get_download(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, GetDownloadRequest>,
    ) -> ServiceResult<Download> {
        Err(error::not_built())
    }

    async fn list_downloads(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, ListDownloadsRequest>,
    ) -> ServiceResult<ListDownloadsResponse> {
        Err(error::not_built())
    }

    async fn create_download(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, CreateDownloadRequest>,
    ) -> ServiceResult<Download> {
        Err(error::not_built())
    }

    async fn retry_download(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, RetryDownloadRequest>,
    ) -> ServiceResult<Download> {
        Err(error::not_built())
    }

    async fn delete_download(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, DeleteDownloadRequest>,
    ) -> ServiceResult<Empty> {
        Err(error::not_built())
    }
}
