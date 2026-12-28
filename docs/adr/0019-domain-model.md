# ADR-0019: Domain model

## Status

Proposed

## Date

2026-12-28

## Context

- The database, the API and the code need one set of things, with clear identities and
  borders.
- Suggestions, history and `dryRun` all describe something that a user wants to
  change.

## Decision

The things themselves, with diagrams, are in [the domain model](../domain-model.md). That page
shows how the model is now, and changes with it. This ADR has the decisions behind it.

### Five subdomains

- **Library:** what we have, and what the game shows.
- **Players:** what a person likes and plays.
- **Discovery:** how songs get here.
- **Access:** who can do what.
- **Changes:** what users do and suggest.

The library knows nobody, and nobody knows about changes. So each part can be understood and tested with only the parts below it.

### Files and database

- The model covers all that the upstream formats can say
  ([ADR-0003](0003-upstream-formats-first.md)). Not every part has a feature from the start.
- **Files are the truth** for what has its home there. The database has only an index of it
  ([ADR-0021](0021-database-model.md)).
- What has its home in the database names songs by folder and charts by hash. So it survives
  when the index is built again.
- **Not entities:** a suggestion and the history are changes. Copies are songs that share a
  chart ([ADR-0020](0020-duplicates.md)). A preview is the notes and music of a song. A series
  is a text in `Pack.ini`. Settings and health belong to the program.

### How a change works

**One record for what a user does to songs and lists.**

- **Kinds:** add to a view, remove from a view, set favorites, edit a playlist, get a pack or
  song, choose the sync. Settings, users and sources are not changes. They are normal calls.
- **A change has** a kind, its songs, the user and key, the player, a reason, a state, and
  what it did.
- **All kinds take the same four steps:**
  1. **Plan:** work out exactly what will be different. `dryRun` stops here.
  2. **Check:** a user without the right gets a waiting change, which is a suggestion. After
     an approval, the plan is made again.
  3. **Do:** write the files.
  4. **Record:** save what was done, such as the songs that were added and the lines that
     left a playlist.
- **There is no undo.** To take back a change, make the opposite one. It can use the songs that
  an earlier change really added, so 200 songs are as easy as one.
- **State is never calculated from changes.** Files and tables hold it. If all changes are
  lost, only history and suggestions are gone.
- What happens in the game, or by hand in the folders, is read from the files. It is not a
  change.

## Alternatives considered

### Event sourcing: the changes are the truth

- The game and people edit the files too, so the changes would never be complete.

### Undo for every kind

- The kinds differ too much: the game may have changed a heart since then, a playlist may have
  new songs, and a download cannot be taken back. Each kind would need its own rules.

### Separate models for suggestions and history

- Each has to describe the same actions, and they would come to differ.

### Goals and tags

- Etterna has goals for a chart, and osu! has tags. DeadSync has no format for them, and nothing
  here blocks them later.

### Notes on songs, and rules for what a player wants

- A rejection has a reason, a playlist can collect songs for beginners, and scores show the
  level of a player. That covers most of it. Both can be added later without changing the
  rest.

## Consequences

- A folder that is renamed is a new song. Hearts and scores stay, because they belong to
  charts.
