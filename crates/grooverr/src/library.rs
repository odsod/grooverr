//! `LibraryService`. It is not built yet.

use buffa_types::google::protobuf::Empty;
use connectrpc::{RequestContext, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    CreateLibraryRequest, DeleteLibraryRequest, GetLibraryRequest, Library, LibraryService,
    ListLibrariesRequest, ListLibrariesResponse, RefreshLibraryRequest,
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
impl LibraryService for App {
    async fn get_library(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, GetLibraryRequest>,
    ) -> ServiceResult<Library> {
        Err(error::not_built())
    }

    async fn list_libraries(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, ListLibrariesRequest>,
    ) -> ServiceResult<ListLibrariesResponse> {
        Err(error::not_built())
    }

    async fn create_library(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, CreateLibraryRequest>,
    ) -> ServiceResult<Library> {
        Err(error::not_built())
    }

    async fn refresh_library(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, RefreshLibraryRequest>,
    ) -> ServiceResult<Library> {
        Err(error::not_built())
    }

    async fn delete_library(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, DeleteLibraryRequest>,
    ) -> ServiceResult<Empty> {
        Err(error::not_built())
    }
}
