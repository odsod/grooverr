//! `PackService`. It is not built yet.

use buffa_types::google::protobuf::Empty;
use connectrpc::{RequestContext, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    DeletePackRequest, GetPackRequest, ListPacksRequest, ListPacksResponse, Pack, PackService,
    UpdatePackRequest,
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
impl PackService for App {
    async fn get_pack(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, GetPackRequest>,
    ) -> ServiceResult<Pack> {
        Err(error::not_built())
    }

    async fn list_packs(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, ListPacksRequest>,
    ) -> ServiceResult<ListPacksResponse> {
        Err(error::not_built())
    }

    async fn update_pack(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, UpdatePackRequest>,
    ) -> ServiceResult<Pack> {
        Err(error::not_built())
    }

    async fn delete_pack(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, DeletePackRequest>,
    ) -> ServiceResult<Empty> {
        Err(error::not_built())
    }
}
