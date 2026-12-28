//! `ChartService`. It is not built yet.

use connectrpc::{RequestContext, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    Chart, ChartService, GetChartRequest, ListChartsRequest, ListChartsResponse,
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
impl ChartService for App {
    async fn get_chart(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, GetChartRequest>,
    ) -> ServiceResult<Chart> {
        Err(error::not_built())
    }

    async fn list_charts(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, ListChartsRequest>,
    ) -> ServiceResult<ListChartsResponse> {
        Err(error::not_built())
    }
}
