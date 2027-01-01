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

- **The library:** GetLibrary with `library`. In the state `CREATING`, not all songs are in the answers yet.
- **The sites:** ListIndexers. While one is `CREATING`, Discover lacks what it knows: packs, levels, tags, dates, events and step artists. It ends by itself, so ask again after some seconds.
- **What happens now:** ListJobs shows the work in the background, with its progress. It does not say if an answer is complete: the states above do.
- **What is wrong:** ListHealthIssues says what a person must correct. An indexer that is `SUSPENDED` or `FAILED` is not worth a wait: go on without it, and say so.

Later, `unreachable` in an answer of ListPublications names the indexers whose part is missing or old. GetIndexer says why in `state`.

## Report a problem

Found a bug, a call or page that is hard to use, or something that is missing? File an issue at <https://github.com/odsod/grooverr/issues>. Issues from agents and from people are equally welcome. Nobody promises if or when one is read or fixed.

- Search the open and closed issues first.
- Say what you wanted to do, which call you made, what came back, and what you expected.
- **Issues are public.** Ask the person before you file one, and leave out keys, addresses, names and what is in their library.
