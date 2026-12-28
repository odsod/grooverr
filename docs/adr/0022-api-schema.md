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

**Normal calls on normal things.** Every list is changed in the same way.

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
| `/series`                              | Series with their packs                              |
| `/pack`, `/pack/{id}`                  | Packs. One pack has its songs                        |
| `/song`, `/song/{id}`                  | Songs, with charts, packs, hearts and best scores    |
| `/song/{id}/audio`, `/song/{id}/image` | Music and banner                                     |
| `/song/{id}/chart/{position}/notes`    | Notes with times ([ADR-0014](0014-chart-preview.md)) |
| `/course`, `/course/{id}`              | Courses with their songs                             |
| `/playlist`                            | Playlists for everybody                              |
| `/player`, `/player/{id}`              | Players                                              |
| `/player/{id}/playlist`, `.../score`   | Playlists with their songs, and plays                |
| `/queue`                               | Downloads                                            |
| `/health`, `/system/status`            | Problems with advice, and versions                   |

- `/song` shows copies as one song ([ADR-0020](0020-duplicates.md)). `copies=separate` shows
  each one.
- Its filters: text, series, pack, view, style, level, tempo, length, heart of a player, played by a
  player, on a playlist, and sync. They are also the filters of the web page.

### Change songs and lists

| Call                                  | Does                                                       |
| ------------------------------------- | ---------------------------------------------------------- |
| `PATCH /view/{name}`                  | Add songs or packs to what the game shows, or remove them  |
| `PATCH /player/{id}/favorite`         | Set or clear hearts on songs, single charts, packs, series |
| `PATCH /player/{id}/playlist/{name}`  | Add songs to a playlist, in a section, or remove them      |
| `PUT /player/{id}/playlist/{name}`    | Write the whole playlist, for a new order or sections      |
| `DELETE /player/{id}/playlist/{name}` | Delete the playlist                                        |
| `PUT /sync`                           | Choose `itg` or `null` for songs or packs                  |
| `POST /queue`                         | Download finds. Optional: the view to add them to          |

```json
PATCH /view/arcade
{ "add": ["3f9a1c22d0b7"], "remove": [], "dryRun": false }
```

- Every `PATCH` takes `add` and `remove`, and the answer says for each song: added, removed,
  already so, or failed with the reason. To repeat a call does no harm.
- The playlists for everybody have the same calls under `/playlist/{name}`.
- A list also adds its songs to the game. To take them out of a list does not remove them from
  the game. The answer names the songs that are now on no list and have no heart.
- `PUT` for a playlist sends the version that the client read. If the list has changed since
  then, the call fails.

### Find

- `GET /find?q=` searches all sources. The answer has the finds, and the sources that
  failed with the reason.
- `POST /find` takes a link or an uploaded archive and gives a find. So links, uploads and
  search results are all downloaded with `POST /queue`.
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

### One call for every change, `POST /change`

- One place for history and approval, but we have neither
  ([ADR-0019](0019-domain-model.md)). Agents and people know normal calls.

### Messages from the server (server-sent events)

- Progress shows at once, but it needs code for connections on both sides. It can be added
  later without changing the rest.

### Folder names as IDs

- Easy to read, but they contain spaces, `#`, `/` in encoded form and other signs that
  break links.

## Consequences

- An agent suggests songs with three calls: search songs, read a playlist, add to a playlist.
- Progress can be 2 s old.
- A renamed folder gets a new ID, and old links to it break.
