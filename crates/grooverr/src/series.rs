//! `SeriesService`. It is not built yet.

use connectrpc::{RequestContext, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    GetSeriesRequest, ListSeriesRequest, ListSeriesResponse, Series, SeriesService,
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
impl SeriesService for App {
    async fn get_series(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, GetSeriesRequest>,
    ) -> ServiceResult<Series> {
        Err(error::not_built())
    }

    async fn list_series(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, ListSeriesRequest>,
    ) -> ServiceResult<ListSeriesResponse> {
        Err(error::not_built())
    }
}
