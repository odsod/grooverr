//! `PlaylistService`. It is not built yet.

use buffa_types::google::protobuf::Empty;
use connectrpc::{RequestContext, ServiceRequest, ServiceResult};
use grooverr_proto::v1::{
    AddPlaylistSongRequest, BatchAddPlaylistSongsRequest, BatchRemovePlaylistSongsRequest,
    CreatePlaylistRequest, DeletePlaylistRequest, GetPlaylistRequest, ListPlaylistsRequest,
    ListPlaylistsResponse, Playlist, PlaylistService, RemovePlaylistSongRequest,
    RenamePlaylistRequest, UpdatePlaylistRequest,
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
impl PlaylistService for App {
    async fn get_playlist(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, GetPlaylistRequest>,
    ) -> ServiceResult<Playlist> {
        Err(error::not_built())
    }

    async fn list_playlists(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, ListPlaylistsRequest>,
    ) -> ServiceResult<ListPlaylistsResponse> {
        Err(error::not_built())
    }

    async fn create_playlist(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, CreatePlaylistRequest>,
    ) -> ServiceResult<Playlist> {
        Err(error::not_built())
    }

    async fn update_playlist(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, UpdatePlaylistRequest>,
    ) -> ServiceResult<Playlist> {
        Err(error::not_built())
    }

    async fn rename_playlist(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, RenamePlaylistRequest>,
    ) -> ServiceResult<Playlist> {
        Err(error::not_built())
    }

    async fn delete_playlist(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, DeletePlaylistRequest>,
    ) -> ServiceResult<Empty> {
        Err(error::not_built())
    }

    async fn add_playlist_song(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, AddPlaylistSongRequest>,
    ) -> ServiceResult<Playlist> {
        Err(error::not_built())
    }

    async fn batch_add_playlist_songs(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, BatchAddPlaylistSongsRequest>,
    ) -> ServiceResult<Playlist> {
        Err(error::not_built())
    }

    async fn remove_playlist_song(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, RemovePlaylistSongRequest>,
    ) -> ServiceResult<Playlist> {
        Err(error::not_built())
    }

    async fn batch_remove_playlist_songs(
        &self,
        _: RequestContext,
        _: ServiceRequest<'_, BatchRemovePlaylistSongsRequest>,
    ) -> ServiceResult<Playlist> {
        Err(error::not_built())
    }
}
