# ADR-0022: API schema

## Status

Proposed

## Date

2026-12-28

## Context

- [ADR-0013](0013-api.md) sets the rules of the API, and the [domain model](../domain-model.md)
  the things in it. This ADR sets the paths and shapes.
- The calls and fields are in the [schema](../../proto/odsod/grooverr/v1/). This ADR has only the
  choices behind them.
- **Find** and **Manage** below still have the older style with REST addresses, until their part of
  the schema is written.

## Decision

**Normal calls on normal things.** Every list is changed in the same way.

### Library and players

- **IDs:** a pack or song has a short ID, made by hashing its folder names. It stays the same
  when the index is built again. A player has the `Guid`, and a chart its hash.
- A list of songs shows copies as one song ([ADR-0020](0020-duplicates.md)), and can show each one.
- A list also adds its songs to the game. To take them out of a list does not remove them from
  the game. The answer names the songs that are now on no list and have no heart.
- To write a whole playlist, a client sends the version that it read. If the list has changed since
  then, the call fails.
- A summary for each player has the plays and results by level, so that nobody must read all scores
  to choose songs.
- The habits, such as the playlists `Suggestions` and `Not for me`, are in the comment of the
  service, where agents read them.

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

- An agent suggests songs with a few calls: read the summary, search songs, add to a playlist.
- Progress can be 2 s old.
- A renamed folder gets a new ID, and old links to it break.
