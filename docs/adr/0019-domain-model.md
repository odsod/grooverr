# ADR-0019: Domain model

## Status

Proposed

## Date

2026-12-28

## Context

- The database, the API and the code need one set of things, with clear identities and
  borders.
- An agent or a friend can propose songs to a player. That needs a place in the model.

## Decision

The things themselves, with diagrams, are in [the domain model](../domain-model.md). That page
shows how the model is now, and changes with it. This ADR has the decisions behind it.

### Four subdomains

- **Catalog:** what we have, and what the game shows.
- **Players:** what a person likes and plays.
- **Discovery:** how songs get here.
- **Access:** who can do what.

The catalog knows nobody. The one exception is the filter of a projection, which can ask for hearts and lists. Discovery knows the user who asked for a
download. So each part can be understood with only the parts below it. They are for the reader:
the code follows the resources ([ADR-0016](0016-code-structure.md)).

### Files and database

- The model covers all that the upstream formats can say
  ([ADR-0003](0003-upstream-formats-first.md)). Not every part has a feature from the start.
- **Files are the truth** for what has its home there. The database has only an index of it
  ([ADR-0021](0021-database-model.md)).
- What has its home in the database names songs by folder and charts by hash. So it survives
  when the index is built again.
- **Chart and song:** a player likes and plays a chart, and the files are songs
  ([ADR-0022](0022-api-schema.md#songs-and-charts)).
- **Chart and steps:** a chart is known by its hash, and steps are a chart as one song has it. Upstream calls
  that `Steps` too ([research](../research/itgmania.md)).
- **Not entities:** a suggestion is a playlist. Copies are songs that share a
  chart ([ADR-0020](0020-duplicates.md)). A preview is the notes and music of a song. A health issue is a problem of another
  thing, or of the server.

### Suggestions are playlists

- To suggest songs, put them on a playlist, such as `Suggestions`. It shows in the game, so the
  player judges a song by dancing to it.
- Section titles give the reasons. A player who does not want a song moves it to a playlist such
  as `Not for me`, which agents read first. These names are a habit, not a rule in the code.
- A song that is not in the catalog cannot be on a playlist. It is downloaded first, by a user
  who has the right to do that.

### Actions are normal calls

- A heart, a playlist, the filter of a projection and the sync are changed at once. Grooverr writes down
  who changed what ([ADR-0012](0012-users-and-rights.md#login-and-keys)), but not the old values. A download is an entity, because it takes time and can fail.

## Alternatives considered

### Suggestions with approval, as in Seerr

- It needs a suggestion, its songs, states and rejections: a second kind of list beside
  playlists. Approval protects little, because a song in the game is only a link. If agents
  download too much, a download can get a state that waits for approval.

### Changes that can be taken back

- The game and people change the files too, so what we have of the past is never complete. Undo needs
  its own rules for hearts, playlists and downloads.

### Goals and tags

- Etterna has goals for a chart, and osu! has tags. DeadSync has no format for them, and nothing
  here blocks them later.

### Notes on songs, and rules for what a player wants

- A playlist can collect songs for beginners, and scores show the
  level of a player. That covers most of it. Both can be added later without changing the
  rest.

## Consequences

- A folder that is renamed is a new song. Hearts and scores stay, because they belong to
  charts.
- Who changed a playlist is in the activity. Why a song is on it is only in the title of its section.
- A song that a player does not want can be suggested again by an agent that does not look.
