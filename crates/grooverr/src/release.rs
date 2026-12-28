//! `ReleaseService`. It is not built yet.

use connectrpc::{RequestContext, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    GetReleasePreviewRequest, GetReleaseRequest, ListReleasesRequest, ListReleasesResponse,
    Release, ReleasePreview, ReleaseService,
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
impl ReleaseService for App {
    async fn get_release(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, GetReleaseRequest>,
    ) -> ServiceResult<Release> {
        Err(error::not_built())
    }

    async fn list_releases(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, ListReleasesRequest>,
    ) -> ServiceResult<ListReleasesResponse> {
        Err(error::not_built())
    }

    async fn get_release_preview(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, GetReleasePreviewRequest>,
    ) -> ServiceResult<ReleasePreview> {
        Err(error::not_built())
    }
}
