//! `SongService`. It is not built yet.

use buffa_types::google::protobuf::Empty;
use connectrpc::{RequestContext, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    DeleteSongRequest, GetSongPreviewRequest, GetSongRequest, ListSongsRequest, ListSongsResponse,
    Song, SongPreview, SongService, UpdateSongRequest,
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
impl SongService for App {
    async fn get_song(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, GetSongRequest>,
    ) -> ServiceResult<Song> {
        Err(error::not_built())
    }

    async fn list_songs(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, ListSongsRequest>,
    ) -> ServiceResult<ListSongsResponse> {
        Err(error::not_built())
    }

    async fn update_song(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, UpdateSongRequest>,
    ) -> ServiceResult<Song> {
        Err(error::not_built())
    }

    async fn delete_song(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, DeleteSongRequest>,
    ) -> ServiceResult<Empty> {
        Err(error::not_built())
    }

    async fn get_song_preview(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, GetSongPreviewRequest>,
    ) -> ServiceResult<SongPreview> {
        Err(error::not_built())
    }
}
