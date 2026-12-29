# Grooverr API

Each call is a `POST` with JSON:

```sh
curl -sS "$GROOVERR_URL/grooverr.v1.SongService/ListSongs" \
  -H "Authorization: Bearer $GROOVERR_API_KEY" -H "Content-Type: application/json" \
  -d '{"parent": "packs/-", "filter": "search(\"get lucky\")", "maxPageSize": 5}'
```

**Before you call a method, read its page,** `/docs/<Method>`: what it does, and each field of the request and the answer. Several names give one page: `/docs/ListSongs,AddPlaylistSong`. A type or a service has a page too, such as `/docs/Song`.

- **Fields:** one with `?` can be left out. One with `readonly` is set by the server, which ignores it in a request.
- **Not set** is not the same as empty or zero. A field that is not set is not in the answer.
- **Paths:** each thing has a `path`, such as `packs/itl-online-2024-e29c1c`. Take it from an answer and do not make it up. In a `parent`, `-` means all: `packs/-`.
- **You:** `users/me` is the user of the key, and GetUserAccess with `users/me/access` says what they can do. To find a player, call ListPlayers: `players/me` is only there if your user has a player.
- **Lists:** some have no `parent`, such as ListCharts. `totalSize` says how many there are. If there is a `nextPageToken`, send it as `pageToken` to get more. Ask for what you need with `filter`.
- **Updates:** `updateMask` is one text with the fields to write, such as `"displayName,levels"`. If the thing has an `etag`, send back the one that you read.
- **Slow work:** the answer comes at once. Then call the Get method until `state` says that it is done.
- **Not built yet:** a method that says so always fails. Do not call it, and tell the person.
- **Errors:** `message` says what is wrong and how to go on. If a role is too low, tell the person, and do not try again.

## Guides

- [Suggest songs](/docs/guides/suggest-songs): From the wish of a person to songs on a playlist, with a reason.
- [Find and download songs](/docs/guides/find-and-download): From a name or a link to songs in the catalog, and into the game.

## Methods

### [ActivityService](/docs/ActivityService)
- [GetActivity](/docs/GetActivity): Needs Member. Gets an activity, with all that it changed.
- [ListActivities](/docs/ListActivities): Needs Member. Finds activities, such as by user, API key, or what was changed.

### [ApiKeyService](/docs/ApiKeyService)
- [GetApiKey](/docs/GetApiKey): Needs Member for your own, Admin for others. Gets an API key, without its `secretValue`.
- [ListApiKeys](/docs/ListApiKeys): Needs Member for your own, Admin for others. Lists the API keys of a user, by name.
- [CreateApiKey](/docs/CreateApiKey): Needs Member for your own, Admin for others. Makes an API key.
- [DeleteApiKey](/docs/DeleteApiKey): Needs Member for your own, Admin for others. Deletes an API key.

### [ChartService](/docs/ChartService)
- [GetChart](/docs/GetChart): Needs Member. Gets a chart.
- [ListCharts](/docs/ListCharts): Needs Member. Finds charts, such as by level, steps type, pattern, or what a player has not played.

### [CourseService](/docs/CourseService)
- [GetCourse](/docs/GetCourse): Needs Member. Gets a course.
- [ListCourses](/docs/ListCourses): Needs Member. Lists courses, by name.
- [CreateCourse](/docs/CreateCourse): Needs Editor. Makes a course, as a new `.crs` file with its name.
- [UpdateCourse](/docs/UpdateCourse): Needs Editor. Changes a course.
- [DeleteCourse](/docs/DeleteCourse): Needs Editor. Deletes the file of a course.

### [DownloadService](/docs/DownloadService)
- [GetDownload](/docs/GetDownload): Needs Member. Gets a download, with its progress.
- [ListDownloads](/docs/ListDownloads): Needs Member. Finds downloads, such as those still at work.
- [CreateDownload](/docs/CreateDownload): Needs Editor. Gets a pack or a song into the catalog, from a release or a link.
- [RetryDownload](/docs/RetryDownload): Needs Editor. Starts a download again that has `FAILED`.
- [DeleteDownload](/docs/DeleteDownload): Needs Editor. Deletes a download from the list, and stops it if it is at work.

### [FavoriteService](/docs/FavoriteService)
- [GetFavorite](/docs/GetFavorite): Needs Member. Gets a favorite.
- [ListFavorites](/docs/ListFavorites): Needs Member. Finds the hearts of one player, or of all players.
- [CreateFavorite](/docs/CreateFavorite): Needs Member for your own, Editor for others. Sets a heart.
- [BatchCreateFavorites](/docs/BatchCreateFavorites): Needs Member for your own, Editor for others. Sets many hearts, such as one for each chart of a song: all or none.
- [DeleteFavorite](/docs/DeleteFavorite): Needs Member for your own, Editor for others. Clears a heart.
- [BatchDeleteFavorites](/docs/BatchDeleteFavorites): Needs Member for your own, Editor for others. Clears many hearts: all or none.

### [HealthIssueService](/docs/HealthIssueService)
- [GetHealthIssue](/docs/GetHealthIssue): Needs Member. Gets a health issue.
- [ListHealthIssues](/docs/ListHealthIssues): Needs Member. Lists health issues: those of the server itself first, and then by the path of the resource.

### [IndexerService](/docs/IndexerService)
- [GetIndexer](/docs/GetIndexer): Needs Member. Gets an indexer.
- [ListIndexers](/docs/ListIndexers): Needs Member. Lists indexers, by name.
- [UpdateIndexer](/docs/UpdateIndexer): Needs Admin. Turns an indexer on or off, or sets its cookie.
- [TestIndexer](/docs/TestIndexer): Needs Admin. Checks now if a site works, such as after a new cookie.

### [LibraryService](/docs/LibraryService)
- [GetLibrary](/docs/GetLibrary): Needs Member. Gets a library.
- [ListLibraries](/docs/ListLibraries): Needs Member. Lists libraries, the first added first.
- [CreateLibrary](/docs/CreateLibrary): Needs Admin. Adds a folder with songs to the catalog.
- [RefreshLibrary](/docs/RefreshLibrary): Needs Member. Looks for new and changed songs in a library, which is only needed if a change does not show by itself.
- [DeleteLibrary](/docs/DeleteLibrary): Needs Admin. Takes a library out of the catalog.

### [PackService](/docs/PackService)
- [GetPack](/docs/GetPack): Needs Member. Gets a pack.
- [ListPacks](/docs/ListPacks): Needs Member. Finds packs, such as by name, year, series, or when they came into the catalog.
- [UpdatePack](/docs/UpdatePack): Needs Editor. Corrects the name, series or year of a pack, or chooses its sync.
- [DeletePack](/docs/DeletePack): Needs Admin. Deletes the original files of a pack.

### [PlayerService](/docs/PlayerService)
- [GetPlayer](/docs/GetPlayer): Needs Member. Gets a player.
- [ListPlayers](/docs/ListPlayers): Needs Member. Lists players, by name.
- [GetPlayerStats](/docs/GetPlayerStats): Needs Member. Gets what a player dances and likes: read it before you choose songs for them.
- [CreatePlayer](/docs/CreatePlayer): Needs Admin. Makes a player: a new profile for the game, with its normal options.
- [UpdatePlayer](/docs/UpdatePlayer): Needs Member for your own, Editor for others. Changes the name or the initials of a player.

### [PlaylistService](/docs/PlaylistService)
- [GetPlaylist](/docs/GetPlaylist): Needs Member. Gets a playlist with its songs.
- [ListPlaylists](/docs/ListPlaylists): Needs Member. Finds playlists, such as those of a player, or all that have a song.
- [CreatePlaylist](/docs/CreatePlaylist): Needs Member for your own, Editor for others. Makes a playlist.
- [UpdatePlaylist](/docs/UpdatePlaylist): Needs Member for your own, Editor for others. Writes all sections of a playlist at once, such as for a new order.
- [RenamePlaylist](/docs/RenamePlaylist): Needs Member for your own, Editor for others. Gives a playlist another name, and so another path.
- [DeletePlaylist](/docs/DeletePlaylist): Needs Member for your own, Editor for others. Deletes a playlist.
- [AddPlaylistSong](/docs/AddPlaylistSong): Needs Member for your own, Editor for others. Adds one song to a playlist, at the end of a section.
- [BatchAddPlaylistSongs](/docs/BatchAddPlaylistSongs): Needs Member for your own, Editor for others. Adds many songs to a playlist, in order: all or none.
- [RemovePlaylistSong](/docs/RemovePlaylistSong): Needs Member for your own, Editor for others. Removes one song from a playlist.
- [BatchRemovePlaylistSongs](/docs/BatchRemovePlaylistSongs): Needs Member for your own, Editor for others. Removes many songs from a playlist: all or none.

### [ProjectionService](/docs/ProjectionService)
- [GetProjection](/docs/GetProjection): Needs Member. Gets a projection.
- [ListProjections](/docs/ListProjections): Needs Member. Lists projections, by name.
- [GetProjectionStats](/docs/GetProjectionStats): Needs Member. Gets what is in a projection, in numbers, such as how many songs there are at each level.
- [CreateProjection](/docs/CreateProjection): Needs Admin. Makes a projection: a new folder that a game can read.
- [UpdateProjection](/docs/UpdateProjection): Needs Editor. Changes the name, the filter or the sync of a projection, and so which songs the game has.
- [RefreshProjection](/docs/RefreshProjection): Needs Member. Reads the folder of a projection again and corrects it, which is only needed after a problem or a change outside
Grooverr.
- [DeleteProjection](/docs/DeleteProjection): Needs Admin. Deletes a projection and its folder.

### [RankingEntryService](/docs/RankingEntryService)
- [GetRankingEntry](/docs/GetRankingEntry): Needs Member. Not built yet, so do not call it: gets one entry of a ranking.
- [ListRankingEntries](/docs/ListRankingEntries): Needs Member. Not built yet, so do not call it: lists the entries of one ranking, in the order of the site.

### [RankingService](/docs/RankingService)
- [GetRanking](/docs/GetRanking): Needs Member. Not built yet, so do not call it: gets a ranking.
- [ListRankings](/docs/ListRankings): Needs Member. Not built yet, so do not call it: lists the rankings of the sites.

### [ReleaseService](/docs/ReleaseService)
- [GetRelease](/docs/GetRelease): Needs Member. Gets a release.
- [ListReleases](/docs/ListReleases): Needs Member. Searches the indexers for packs and songs, by words, type, level, or what the catalog does not have.
- [GetReleasePreview](/docs/GetReleasePreview): Needs Member. Not built yet, so do not call it: gets the music and the notes of a song that an indexer offers, to show and play it before a download.

### [ScoreService](/docs/ScoreService)
- [GetScore](/docs/GetScore): Needs Member. Gets a score.
- [ListScores](/docs/ListScores): Needs Member. Finds plays, such as by level, grade or time, or all plays of a chart.

### [SeriesService](/docs/SeriesService)
- [GetSeries](/docs/GetSeries): Needs Member. Gets a series.
- [ListSeries](/docs/ListSeries): Needs Member. Finds series, such as by name or number of packs.

### [SessionService](/docs/SessionService)
- [GetSession](/docs/GetSession): Needs Member for your own, Admin for others. Gets a session.
- [ListSessions](/docs/ListSessions): Needs Member for your own, Admin for others. Lists the sessions of a user, the newest first.
- [CreateSession](/docs/CreateSession): Needs no login. Logs in.
- [DeleteSession](/docs/DeleteSession): Needs Member for your own, Admin for others. Logs out.

### [SongService](/docs/SongService)
- [GetSong](/docs/GetSong): Needs Member. Gets a song.
- [ListSongs](/docs/ListSongs): Needs Member. Finds songs, such as by title, artist, tempo, or the playlist or projection that has them.
- [UpdateSong](/docs/UpdateSong): Needs Editor. Chooses the sync of a song.
- [DeleteSong](/docs/DeleteSong): Needs Admin. Deletes the original files of a song, such as one that cannot be read, and removes it from all projections.
- [GetSongPreview](/docs/GetSongPreview): Needs Member. Gets the music and the notes of a song, to show and play it.

### [UserService](/docs/UserService)
- [GetUser](/docs/GetUser): Needs Member. Gets a user.
- [ListUsers](/docs/ListUsers): Needs Member. Lists users, by name.
- [GetUserAccess](/docs/GetUserAccess): Needs Member. Gets what a user can do, which GetUser says too.
- [CreateUser](/docs/CreateUser): Needs Admin. Makes a user, who is a Member with no player.
- [UpdateUser](/docs/UpdateUser): Needs Member for your own, Admin for others. Changes the name or the password of a user.
- [UpdateUserAccess](/docs/UpdateUserAccess): Needs Admin. Changes what a user can do, and which player they are.
- [DeleteUser](/docs/DeleteUser): Needs Admin. Deletes a user.
