//! `PlayerService`. It is not built yet.

use connectrpc::{RequestContext, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    CreatePlayerRequest, GetPlayerRequest, GetPlayerStatsRequest, ListPlayersRequest,
    ListPlayersResponse, Player, PlayerService, PlayerStats, UpdatePlayerRequest,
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
impl PlayerService for App {
    async fn get_player(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, GetPlayerRequest>,
    ) -> ServiceResult<Player> {
        Err(error::not_built())
    }

    async fn list_players(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, ListPlayersRequest>,
    ) -> ServiceResult<ListPlayersResponse> {
        Err(error::not_built())
    }

    async fn get_player_stats(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, GetPlayerStatsRequest>,
    ) -> ServiceResult<PlayerStats> {
        Err(error::not_built())
    }

    async fn create_player(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, CreatePlayerRequest>,
    ) -> ServiceResult<Player> {
        Err(error::not_built())
    }

    async fn update_player(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, UpdatePlayerRequest>,
    ) -> ServiceResult<Player> {
        Err(error::not_built())
    }
}
