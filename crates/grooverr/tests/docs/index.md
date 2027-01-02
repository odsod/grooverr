# Grooverr API

Each call is a `POST` with JSON:

```sh
curl -sS "$GROOVERR_URL/grooverr.v1.SongService/ListSongs" \
  -H "Authorization: Bearer $GROOVERR_API_KEY" -H "Content-Type: application/json" \
  -d '{"parent": "packs/-", "filter": "search(\"get lucky\")", "maxPageSize": 5}'
```

Find the right call in three steps, and read only what you need:

1. Choose the services in the list below.
2. Choose the methods on the pages of the services: `/docs/SongService,PlaylistService`.
3. **Before you call a method, read its page:** what it does, and each field of the request and the answer. Several names give one page: `/docs/ListSongs,AddPlaylistSong`. A type has a page too, such as `/docs/Song`.

If a guide fits the task, start there: it names the methods.

- **Fields:** one with `?` can be left out. One with `readonly` is set by the server, which ignores it in a request.
- **Not set** is not the same as empty or zero. A field that is not set is not in the answer.
- **Paths:** each thing has a `path`, such as `packs/itl-online-2024-e29c1c`. Take it from an answer and do not make it up. In a `parent`, `-` means all: `packs/-`.
- **You:** `users/me` is the user of the key, and GetUserAccess with `users/me/access` says what they can do. To find a player, call ListPlayers: `players/me` is only there if your user has a player.
- **Lists:** some have no `parent`, such as ListCharts. `totalSize` says how many there are. If there is a `nextPageToken`, send it as `pageToken` to get more. Ask for what you need with `filter`.
- **Updates:** `updateMask` is one text with the fields to write, such as `"displayName,levels"`. If the thing has an `etag`, send back the one that you read.
- **Slow work:** the answer comes at once. Then call the Get method until `state` says that it is done.
- **Errors:** `message` says what is wrong and how to go on. If a role is too low, tell the person, and do not try again.

## Is the server ready?

A new server needs some minutes until it knows its songs and the sites. Until then, a list can look complete and is not. Look at these once, before you search:

- **The library:** ListSongFolders. While one is `INITIALIZING`, not all songs are in the answers yet.
- **The sites:** ListSites. While one is `INITIALIZING`, Discover lacks what it knows: packs, levels, tags, dates, events and step artists. It ends by itself, so ask again after some seconds.
- **What happens now:** ListJobs shows the work in the background, with its progress. It does not say if an answer is complete: the states above do.
- **What is wrong:** ListHealthIssues says what a person must correct. A site that is `SUSPENDED` or `FAILED` is not worth a wait: go on without it, and say so.

Later, `unreachable` in an answer of ListPublications names the sites whose part is missing or old. GetSite says why in `state`.

## Report a problem

Found a bug, a call or page that is hard to use, or something that is missing? File an issue at <https://github.com/odsod/grooverr/issues>. Issues from agents and from people are equally welcome. Nobody promises if or when one is read or fixed.

- Search the open and closed issues first.
- Say what you wanted to do, which call you made, what came back, and what you expected.
- **Issues are public.** Ask the person before you file one, and leave out keys, addresses, names and what is in their library.

## Guides

- [Set up Grooverr](/docs/guides/set-up): From a computer with a dance game, or only a folder with songs, to a server that shows the songs and the scores of its player.
- [Start a library](/docs/guides/start-a-library): From an empty library to the first songs that a person likes, in one conversation.
- [Correct packs and songs](/docs/guides/correct-packs): From a pack with a wrong name, no series or the wrong sync to one that is right in the game.
- [Put packs into series](/docs/guides/organize-packs): From a long list of packs to a few series, each with its packs in the right order.
- [Put the series in an order](/docs/guides/order-series): From the wish of a person to a list in the game that starts with the series they play most.
- [Suggest songs](/docs/guides/suggest-songs): From the wish of a person to songs on a playlist, with a reason.
- [Find and download songs](/docs/guides/find-and-download): From a name or a link to songs in the library, and into the game.
- [Install Grooverr](/docs/guides/install): From a folder with songs to a server that starts by itself, with the settings, backups and upgrades.

## Services

- [ActivityService](/docs/ActivityService): See what users and their programs did, and who changed something.
- [ApiKeyService](/docs/ApiKeyService): Make, list and delete the API keys that programs and agents call with.
- [ChartService](/docs/ChartService): Find something to play: charts by level, patterns, hearts, or what a player has not played.
- [CourseService](/docs/CourseService): Make and change courses: songs played in a row.
- [DownloadService](/docs/DownloadService): Get packs and songs into the library, from a release, a link or an upload, and follow the progress.
- [EventService](/docs/EventService): Find the events that people play in, now and before.
- [FavoriteService](/docs/FavoriteService): Read, set and clear the hearts of a player on charts, packs and series.
- [GameProfileService](/docs/GameProfileService): See which people each game knows, and say who is who.
- [GameService](/docs/GameService): Say which games people play here, and where their data folders are.
- [HealthIssueService](/docs/HealthIssueService): See what is wrong on the server, and what a person must correct.
- [JobService](/docs/JobService): See what Grooverr does by itself in the background, and what it did in the last 30 days.
- [LibraryService](/docs/LibraryService): See how much is in the library, and say if the sync of the songs is measured.
- [PackService](/docs/PackService): Find the packs of the library, correct their name, series, sort title, year, banner or sync, convert old songs, restore them, and delete them.
- [PlayService](/docs/PlayService): See what players have played, when, and how well.
- [PlayerService](/docs/PlayerService): Find the people who dance, and what each one dances and likes.
- [PlaylistService](/docs/PlaylistService): Make and change lists of songs, to suggest songs to a player or to choose what a game has.
- [PublicationService](/docs/PublicationService): Find packs to get, from all sites at once.
- [PublicationSongService](/docs/PublicationSongService): Find songs to get, in one pack or in all.
- [ReleaseService](/docs/ReleaseService): Search the sites for packs and songs that the library does not have yet.
- [SeriesService](/docs/SeriesService): Find packs that belong together, such as the yearly packs of one maker, and put them in an order for the game.
- [SessionService](/docs/SessionService): Log in and out in a browser, which a program with an API key does not need.
- [SitePlayService](/docs/SitePlayService): See what people on sites such as ArrowCloud have been playing.
- [SiteProfileService](/docs/SiteProfileService): Find people on sites such as ArrowCloud, and choose whose plays Grooverr reads.
- [SiteService](/docs/SiteService): Set up the sites that the catalogue is made from: turn them on, say which comes first, and test them.
- [SongFolderService](/docs/SongFolderService): Say where the packs are, in one directory or in several.
- [SongService](/docs/SongService): Find the songs of the library by title, artist or what uses them, convert old ones, correct their sync, restore them, and delete them.
- [StepArtistService](/docs/StepArtistService): Find those who make steps.
- [UserService](/docs/UserService): Manage the people and agents that use Grooverr, and what each one can do.
