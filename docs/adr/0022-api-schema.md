# ADR-0022: API schema

## Status

Proposed

## Date

2026-12-28

## Context

- [ADR-0013](0013-api.md) sets the rules of the API, and the [domain model](../domain-model.md)
  the things in it. This ADR sets the paths and shapes.
- The exact fields are in the OpenAPI file, which is generated from the code. This ADR has
  only what shapes the rest.

## Decision

**Read things with `GET`. Change songs and lists with one call: `POST /change`.**

### Conventions

- `camelCase` fields and paths in the singular, as in Sonarr: `/song`, not `/songs`.
- **IDs:** a pack or song has a short ID, made by hashing its folder names. It stays the same
  when the index is built again. A player has the `Guid`, and a chart its hash.
- **Lists** take `page`, `pageSize`, `sortKey` and `sortDirection`, and answer with
  `records` and `totalRecords`, as in Sonarr.
- **Errors:** `{ "code": "songNotFound", "message": "...", "fix": "..." }`.
- Times are UTC in RFC 3339, lengths are in seconds.

### Read

| Path                                   | Gives                                                |
| -------------------------------------- | ---------------------------------------------------- |
| `/pack`, `/pack/{id}`                  | Packs. One pack has its songs                        |
| `/song`, `/song/{id}`                  | Songs, with charts, packs, hearts and best scores    |
| `/song/{id}/audio`, `/song/{id}/image` | Music and banner                                     |
| `/song/{id}/chart/{position}/notes`    | Notes with times ([ADR-0014](0014-chart-preview.md)) |
| `/course`, `/course/{id}`              | Courses with their songs                             |
| `/playlist`                            | Playlists for everybody                              |
| `/player`, `/player/{id}`              | Players                                              |
| `/player/{id}/playlist`, `.../score`   | Playlists with their songs, and plays                |
| `/change`, `/change/{id}`              | Suggestions (`state=waiting`) and history            |
| `/queue`                               | Downloads                                            |
| `/rejection`                           | What is not wanted                                   |
| `/health`, `/system/status`            | Problems with advice, and versions                   |

- `/song` shows copies as one song ([ADR-0020](0020-duplicates.md)). `copies=separate` shows
  each one.
- Its filters: text, pack, view, style, level, tempo, length, heart of a player, played by a
  player, and sync. They are also the filters of the web page.

### Change

```json
POST /change
{
  "kind": "addToView",
  "view": "arcade",
  "songs": ["3f9a1c22d0b7"],
  "player": null,
  "reason": "Easy songs for a party",
  "dryRun": false
}
```

| Kind             | Needs                                                                      |
| ---------------- | -------------------------------------------------------------------------- |
| `addToView`      | View, songs or packs                                                       |
| `removeFromView` | View, songs or packs                                                       |
| `setFavorite`    | Player, on or off, and songs, single charts, packs or series               |
| `editPlaylist`   | Player or everybody, name, and the whole new list, or nothing to delete it |
| `get`            | Finds. Optional: a view and a playlist to add the songs to                 |
| `chooseSync`     | Songs or packs, `itg` or `null`                                            |

- The answer is the change, with its `state`: `waiting`, `running`, `done`, `failed` or
  `rejected`. Each song in it has its own state.
- `editPlaylist` sends the version that the client read. If the list has changed since then,
  the call fails.
- `/change/{id}/approve` and `/reject` take all songs or some of them. In place of `songs`, a change can take
  `songsOf` with the ID of an earlier change: the songs that it added.
- `DELETE /rejection/{id}` allows a song again.

### Find

- `GET /find?q=` searches all sources. The answer has the finds, and the sources that
  failed with the reason.
- `POST /find` takes a link or an uploaded archive and gives a find. So links, uploads and
  search results are all downloaded with `get`.
- `/find/{id}` has the details. If the source can give a preview, it has the same `audio` and
  `notes` paths as a song.

### Manage

- `/source`, `/user`, `/user/{id}/key` and `/setting` have the usual `GET`, `POST`, `PUT` and
  `DELETE`. `POST /source/test` tries a source. `/source/schema` describes the settings of
  each kind, so that one form serves all.
- `/queue/{id}/retry`, and `DELETE /queue/{id}`.
- `DELETE /pack/{id}` deletes an original. Only for Admin.
- `POST /command` starts work without songs, such as reading the folders again.
- `/login`, `/logout` and `/me`.

### Live data

- A client asks again: every 2 s while something runs, and when its window comes to the
  front. The server sends nothing by itself.

## Alternatives considered

### A path for each action, such as `POST /view/{name}/song`

- More usual, but each path would need its own `dryRun`, suggestion and reason.

### Messages from the server (server-sent events)

- Progress shows at once, but it needs code for connections on both sides. It can be added
  later without changing the rest.

### Folder names as IDs

- Easy to read, but they contain spaces, `#`, `/` in encoded form and other signs that
  break links.

## Consequences

- An agent needs to learn few calls: search songs, find, change, and read the change.
- Progress can be 2 s old.
- A renamed folder gets a new ID, and old links to it break.
