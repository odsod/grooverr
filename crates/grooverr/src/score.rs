//! `ScoreService`. It is not built yet.

use connectrpc::{RequestContext, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    GetScoreRequest, ListScoresRequest, ListScoresResponse, Score, ScoreService,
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
impl ScoreService for App {
    async fn get_score(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, GetScoreRequest>,
    ) -> ServiceResult<Score> {
        Err(error::not_built())
    }

    async fn list_scores(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, ListScoresRequest>,
    ) -> ServiceResult<ListScoresResponse> {
        Err(error::not_built())
    }
}
