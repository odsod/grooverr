# ADR-0022: Resources of the API

## Status

Proposed

## Date

2026-12-28

## Context

- The [domain model](../domain-model.md) says what things there are. The API follows
  [AEP](../aep/README.md), which wants resources with a path and a small set of standard methods.
- The calls and fields are in the [schema](../../proto/odsod/grooverr/v1/). This ADR has the
  choices behind them.

## Decision

**Each call is a verb and a resource, such as `ListSongs`. A standard method comes first, and a
custom method only where none fits.** No call stands without a resource.

### From domain model to resources

- **An entity becomes a resource** if someone gets, lists or changes it by itself.
- **It becomes a field** if it only makes sense as part of another: the charts of a song, the sync
  choice of a song or pack, and the origin of a pack or song.
- **A child has the path of its parent before its own**, if it cannot live without it. All other
  links are fields with a path.
- **What exists once is a singleton:** the preview of a song, the scan, the settings and the health.
- Scores and hearts name a chart by its hash and not by a path, because the same chart is in several
  songs.

### Resources

| Subdomain | Resource    | Path                                               | Standard methods                                | Custom methods                                                               |
| --------- | ----------- | -------------------------------------------------- | ----------------------------------------------- | ---------------------------------------------------------------------------- |
| Library   | Series      | `series/{id}`                                      | Get, List                                       |                                                                              |
|           | Pack        | `packs/{id}`                                       | Get, List, Update, Delete                       |                                                                              |
|           | Song        | `packs/{id}/songs/{id}`                            | Get, List, Update                               |                                                                              |
|           | SongPreview | `packs/{id}/songs/{id}/preview`                    | Get                                             |                                                                              |
|           | Course      | `courses/{id}`                                     | Get, List                                       |                                                                              |
|           | View        | `views/{id}`                                       | Get, List                                       |                                                                              |
|           | ViewSong    | `views/{id}/songs/{id}`                            | Get, List, Create, Delete, both also in a batch |                                                                              |
|           | Scan        | `scan`                                             | Get                                             | StartScan                                                                    |
| Players   | Player      | `players/{id}`, `players/me`                       | Get, List                                       |                                                                              |
|           | Favorite    | `players/{id}/favorites/{id}`                      | Get, List, Create, Delete, both also in a batch |                                                                              |
|           | Playlist    | `players/{id}/playlists/{id}`, or `playlists/{id}` | Get, List, Create, Update, Delete               | RenamePlaylist. AddPlaylistSong and RemovePlaylistSong, both also in a batch |
|           | Score       | `players/{id}/scores/{id}`                         | Get, List                                       |                                                                              |
| Discovery | Source      | `sources/{id}`                                     | Get, List, Create, Update, Delete               | TestSource                                                                   |
|           | Find        | `sources/{id}/finds/{id}`                          | Get, List                                       |                                                                              |
|           | FindPreview | `sources/{id}/finds/{id}/preview`                  | Get                                             |                                                                              |
|           | Download    | `downloads/{id}`                                   | Get, List, Create, Delete                       | RetryDownload                                                                |
| Access    | User        | `users/{id}`, `users/me`                           | Get, List, Create, Update, Delete               |                                                                              |
|           | Key         | `users/{id}/keys/{id}`                             | Get, List, Create, Delete                       |                                                                              |
|           | Session     | `sessions/{id}`, `sessions/current`                | Get, List, Create, Delete                       |                                                                              |
|           | Settings    | `settings`                                         | Get, Update                                     |                                                                              |
|           | Health      | `health`                                           | Get                                             |                                                                              |

- Library and Players are in the schema. Discovery and Access follow.

### Services

**Each resource has its own service with its name**, such as `Song` and `SongService`. So nobody must
guess or look up where a call is.

- A resource that is only a part of its parent is in the service of the parent: SongPreview in
  `SongService`, ViewSong in `ViewService`, and FindPreview in `FindService`.
- The comment of a service has the habits that belong to it.
- Subdomains are not in the names of the API. They say what can depend on what in the code
  ([ADR-0016](0016-code-structure.md)).

### Paths

- What has its home in files gets a short ID, made by hashing its file or folder name. So it stays
  the same when the index is built again. A player has the `Guid`.
- The name of a playlist is its file name. So to rename one is a method of its own, and gives a new
  path.
- `packs/-` as the parent means the songs of all packs. `me` and `current` stand for the user who
  calls.

### One or many

- Each batch method has a single one beside it, and works as in [ADR-0013](0013-api.md).
- **A song in a view and a heart are resources.** They have an ID that a client can make itself, so
  that it can delete one without a search.
- **A song on a playlist is not.** It is a line in a list with an order, and has no identity of its
  own. So a playlist has Add and Remove (AEP-144), and Update for a new order.
- To add a whole pack to the game, list its songs and create them in a batch. A heart on a song is a
  batch with one for each of its charts.

### Other custom methods

- **Rename**, **Start**, **Test** and **Retry** are actions. An update must not have such effects.

### How some things work

- **Copies:** ListSongs shows copies as one song ([ADR-0020](0020-duplicates.md)), and
  `include_copies` shows each.
- **Songs of a list go into the game.** To take them out of a list does not remove them from
  the game.
- **Before a removal**, a client looks at the song: `playlists`, `views` and `favorited_by` say who
  else uses it. So no method needs a trial run.
- **Lost edits:** to write a playlist, a client sends the `etag` that it read. If the list has
  changed since then, the call fails.
- **Level and taste:** a player has a summary, so that nobody must read all scores to choose songs.
- **Search in sources** is ListFinds with the parent `sources/-`. The answer names sources that
  failed in `unreachable`. The ID of a find is made from its ID at the source, so it can be looked up
  later.
- **Links and uploads** become a download at once, in the same queue as finds. An upload is a normal
  HTTP call.
- **A download** has a state. To create it again for the same find gives the one that exists. To
  delete it also stops it.
- **Login** creates a session, and logout deletes it.
- **To delete a pack with songs** needs `force`.
- **Habits**, such as the playlists `Suggestions` and `Not for me`, are in the comment of
  `PlaylistService`, where agents read them.
- **Live data:** a client asks again, every 2 s while something runs, and when its window comes to
  the front. The server sends nothing by itself.

## Alternatives considered

### One service for each subdomain

- Four services show the parts of grooverr. But a caller must know that a score belongs to Players, the
  files get long, and settings and health fit nowhere.

### Charts as resources of their own

- Clean on paper, but nobody works with a chart without its song, and level and step artist belong to
  the song.

### Add and Remove for all sets, with songs, packs and hashes in one list

- One call adds a pack, or a heart to a whole song. But it needs its own form of answer, and hides
  that hearts and songs in a view are things with a path.

### Folder names as IDs

- Easy to read, but they contain spaces, `#`, `/` in encoded form and other signs that
  break links.

### Messages from the server

- Progress shows at once, but it needs code for connections on both sides. It can be added
  later without changing the rest.

## Consequences

- An agent that knows AEP can guess most calls.
- An agent suggests songs with a few calls: get the player, list songs, add to a playlist.
- Progress can be 2 s old.
- A renamed folder gets a new ID, and old links to it break.
