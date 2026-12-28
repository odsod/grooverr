//! `ActivityService`. It is not built yet.

use connectrpc::{RequestContext, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    Activity, ActivityService, GetActivityRequest, ListActivitiesRequest, ListActivitiesResponse,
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
impl ActivityService for App {
    async fn get_activity(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, GetActivityRequest>,
    ) -> ServiceResult<Activity> {
        Err(error::not_built())
    }

    async fn list_activities(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, ListActivitiesRequest>,
    ) -> ServiceResult<ListActivitiesResponse> {
        Err(error::not_built())
    }
}
