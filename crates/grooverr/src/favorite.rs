//! `FavoriteService`. It is not built yet.

use buffa_types::google::protobuf::Empty;
use connectrpc::{RequestContext, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    BatchCreateFavoritesRequest, BatchCreateFavoritesResponse, BatchDeleteFavoritesRequest,
    CreateFavoriteRequest, DeleteFavoriteRequest, Favorite, FavoriteService, GetFavoriteRequest,
    ListFavoritesRequest, ListFavoritesResponse,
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
impl FavoriteService for App {
    async fn get_favorite(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, GetFavoriteRequest>,
    ) -> ServiceResult<Favorite> {
        Err(error::not_built())
    }

    async fn list_favorites(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, ListFavoritesRequest>,
    ) -> ServiceResult<ListFavoritesResponse> {
        Err(error::not_built())
    }

    async fn create_favorite(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, CreateFavoriteRequest>,
    ) -> ServiceResult<Favorite> {
        Err(error::not_built())
    }

    async fn batch_create_favorites(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, BatchCreateFavoritesRequest>,
    ) -> ServiceResult<BatchCreateFavoritesResponse> {
        Err(error::not_built())
    }

    async fn delete_favorite(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, DeleteFavoriteRequest>,
    ) -> ServiceResult<Empty> {
        Err(error::not_built())
    }

    async fn batch_delete_favorites(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, BatchDeleteFavoritesRequest>,
    ) -> ServiceResult<Empty> {
        Err(error::not_built())
    }
}
