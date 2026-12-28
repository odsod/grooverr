//! `ProjectionService`. It is not built yet.

use buffa_types::google::protobuf::Empty;
use connectrpc::{RequestContext, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    CreateProjectionRequest, DeleteProjectionRequest, GetProjectionRequest,
    GetProjectionStatsRequest, ListProjectionsRequest, ListProjectionsResponse, Projection,
    ProjectionService, ProjectionStats, RefreshProjectionRequest, UpdateProjectionRequest,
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
impl ProjectionService for App {
    async fn get_projection(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, GetProjectionRequest>,
    ) -> ServiceResult<Projection> {
        Err(error::not_built())
    }

    async fn list_projections(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, ListProjectionsRequest>,
    ) -> ServiceResult<ListProjectionsResponse> {
        Err(error::not_built())
    }

    async fn get_projection_stats(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, GetProjectionStatsRequest>,
    ) -> ServiceResult<ProjectionStats> {
        Err(error::not_built())
    }

    async fn create_projection(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, CreateProjectionRequest>,
    ) -> ServiceResult<Projection> {
        Err(error::not_built())
    }

    async fn update_projection(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, UpdateProjectionRequest>,
    ) -> ServiceResult<Projection> {
        Err(error::not_built())
    }

    async fn refresh_projection(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, RefreshProjectionRequest>,
    ) -> ServiceResult<Projection> {
        Err(error::not_built())
    }

    async fn delete_projection(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, DeleteProjectionRequest>,
    ) -> ServiceResult<Empty> {
        Err(error::not_built())
    }
}
