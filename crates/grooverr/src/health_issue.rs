//! `HealthIssueService`. It is not built yet.

use connectrpc::{RequestContext, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    GetHealthIssueRequest, HealthIssue, HealthIssueService, ListHealthIssuesRequest,
    ListHealthIssuesResponse,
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
impl HealthIssueService for App {
    async fn get_health_issue(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, GetHealthIssueRequest>,
    ) -> ServiceResult<HealthIssue> {
        Err(error::not_built())
    }

    async fn list_health_issues(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, ListHealthIssuesRequest>,
    ) -> ServiceResult<ListHealthIssuesResponse> {
        Err(error::not_built())
    }
}
