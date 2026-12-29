//! What sites say is good (ADR-0030). Not built yet.

use connectrpc::{RequestContext, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    GetRankingEntryRequest, GetRankingRequest, ListRankingEntriesRequest,
    ListRankingEntriesResponse, ListRankingsRequest, ListRankingsResponse, Ranking, RankingEntry,
    RankingEntryService, RankingService,
};

use crate::{app::App, server::error};

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
#[expect(clippy::unused_async_trait_impl, reason = "not built yet")]
impl RankingService for App {
    async fn get_ranking(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, GetRankingRequest>,
    ) -> ServiceResult<Ranking> {
        Err(error::not_built())
    }

    async fn list_rankings(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, ListRankingsRequest>,
    ) -> ServiceResult<ListRankingsResponse> {
        Err(error::not_built())
    }
}

#[expect(
    refining_impl_trait,
    reason = "a method answers with its message, and nobody needs another type"
)]
#[expect(clippy::unused_async_trait_impl, reason = "not built yet")]
impl RankingEntryService for App {
    async fn get_ranking_entry(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, GetRankingEntryRequest>,
    ) -> ServiceResult<RankingEntry> {
        Err(error::not_built())
    }

    async fn list_ranking_entries(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, ListRankingEntriesRequest>,
    ) -> ServiceResult<ListRankingEntriesResponse> {
        Err(error::not_built())
    }
}
