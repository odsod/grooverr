//! The rules of the schema for each request.

use std::{collections::HashMap, fmt::Write};

use buffa::{Message, MessageName};
use grooverr_proto::v1::{self, ErrorReason};
use protovalidate_buffa::{Subscript, Validate, Violation};

use crate::server::error::{self, Error, Mistake};

/// Checks the bytes of one kind of request.
pub type Rules = fn(&[u8]) -> Result<Vec<Mistake>, Error>;

macro_rules! rules {
    ($($request:ident)*) => { HashMap::from([$((v1::$request::FULL_NAME, check::<v1::$request> as Rules)),*]) };
}

/// The rules by the full name of the request. A request that is missing here stops the server at start.
#[must_use]
pub fn all() -> HashMap<&'static str, Rules> {
    rules! {
        AddPlaylistSongRequest
        BatchAddPlaylistSongsRequest
        BatchCorrectPackSyncsRequest
        BatchCorrectSongSyncsRequest
        BatchCreateDownloadsRequest
        BatchCreateFavoritesRequest
        BatchDeleteFavoritesRequest
        BatchRemovePlaylistSongsRequest
        BatchRestorePacksRequest
        BatchRestoreSongsRequest
        BatchUpdateIndexersRequest
        BatchUpdatePacksRequest
        CorrectPackSyncRequest
        CorrectSongSyncRequest
        CreateApiKeyRequest
        CreateCourseRequest
        CreateDownloadRequest
        CreateFavoriteRequest
        CreatePlayerRequest
        CreatePlaylistRequest
        CreateSessionRequest
        CreateUserRequest
        DeleteApiKeyRequest
        DeleteCourseRequest
        DeleteDownloadRequest
        DeleteFavoriteRequest
        DeletePackRequest
        DeletePlaylistRequest
        DeleteSessionRequest
        DeleteSongRequest
        DeleteUserRequest
        GetActivityRequest
        GetApiKeyRequest
        GetChartRequest
        GetCourseRequest
        GetDownloadRequest
        GetEventRequest
        GetFavoriteRequest
        GetLibraryRequest
        GetHealthIssueRequest
        GetIndexerRequest
        GetPackRequest
        GetPlayerRequest
        GetPublicationRequest
        GetPublicationSongRequest
        GetPublicationStatsRequest
        GetPlayerStatsRequest
        GetPlaylistRequest
        GetReleasePreviewRequest
        GetReleaseRequest
        GetScoreRequest
        GetSeriesRequest
        GetSessionRequest
        GetSongPreviewRequest
        GetSongRequest
        GetStepArtistRequest
        GetUserAccessRequest
        GetUserRequest
        LinkPublicationRequest
        ListActivitiesRequest
        ListApiKeysRequest
        ListChartsRequest
        ListCoursesRequest
        ListDownloadsRequest
        ListEventsRequest
        ListFavoritesRequest
        ListHealthIssuesRequest
        ListIndexersRequest
        ListPacksRequest
        ListPlayersRequest
        ListPublicationsRequest
        ListPublicationSongsRequest
        ListPlaylistsRequest
        ListReleasesRequest
        ListScoresRequest
        ListSeriesRequest
        ListSessionsRequest
        ListSongsRequest
        ListStepArtistsRequest
        ListUsersRequest
        OrderSeriesRequest
        RefreshIndexerRequest
        RefreshLibraryRequest
        RemovePlaylistSongRequest
        RestorePackRequest
        RestoreSongRequest
        RenamePlaylistRequest
        RetryDownloadRequest
        TestIndexerRequest
        UpdateCourseRequest
        UpdateIndexerRequest
        UpdatePackRequest
        UpdatePlayerRequest
        UpdatePlaylistRequest
        UpdateUserAccessRequest
        UpdateUserRequest
        UploadPackBannerRequest
    }
}

fn check<M: Message + Default + Validate>(request: &[u8]) -> Result<Vec<Mistake>, Error> {
    let request = M::decode_from_slice(request).map_err(|error| error::internal(&error))?;
    let Err(error) = request.validate() else {
        return Ok(Vec::new());
    };
    if let Some(fault) = error.compile_error.or(error.runtime_error) {
        return Err(error::internal(&format!(
            "a rule of the schema is wrong: {fault}"
        )));
    }
    Ok(error.violations.iter().map(to_mistake).collect())
}

fn to_mistake(violation: &Violation) -> Mistake {
    let mut field = String::new();
    for element in &violation.field.elements {
        if !field.is_empty() {
            field.push('.');
        }
        field.push_str(element.field_name.as_deref().unwrap_or_default());
        if let Some(Subscript::Index(index)) = element.subscript {
            write!(field, "[{index}]").expect("a text takes all");
        }
    }
    // The texts of the rules in our schema have no end mark, as those of `buf.validate`.
    Mistake {
        field,
        reason: ErrorReason::INVALID_FIELD,
        description: format!("{}.", violation.message),
        suggestion: None,
    }
}
