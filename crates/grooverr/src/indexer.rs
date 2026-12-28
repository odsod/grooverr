//! `IndexerService`. It is not built yet.

use connectrpc::{RequestContext, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    GetIndexerRequest, Indexer, IndexerService, ListIndexersRequest, ListIndexersResponse,
    TestIndexerRequest, UpdateIndexerRequest,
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
impl IndexerService for App {
    async fn get_indexer(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, GetIndexerRequest>,
    ) -> ServiceResult<Indexer> {
        Err(error::not_built())
    }

    async fn list_indexers(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, ListIndexersRequest>,
    ) -> ServiceResult<ListIndexersResponse> {
        Err(error::not_built())
    }

    async fn update_indexer(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, UpdateIndexerRequest>,
    ) -> ServiceResult<Indexer> {
        Err(error::not_built())
    }

    async fn test_indexer(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, TestIndexerRequest>,
    ) -> ServiceResult<Indexer> {
        Err(error::not_built())
    }
}
