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
