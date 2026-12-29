# ADR-0003: Upstream formats first

## Status

Proposed

## Date

2026-12-28

## Context

- A server with its own layout and metadata works only with libraries that it
  made.
- DeadSync and ITGmania share most formats, and packs are published in them.

## Decision

Use the upstream format as it is. If something is missing, propose it upstream
before we invent our own.

| Data           | Upstream format                                                                                     |
| -------------- | --------------------------------------------------------------------------------------------------- |
| Songs          | `<Pack>/<Song>/` with `.ssc` or `.sm`                                                               |
| Pack metadata  | `Pack.ini`: `DisplayTitle`, `SortTitle`, `Series`, `Year`, `SyncOffset`                             |
| Chart identity | The 16-digit chart hash of GrooveStats and DeadSync                                                 |
| Favorites      | `favorites.txt`, `favorited_packs.txt` and `favorited_series.txt` in a DeadSync profile             |
| Playlists      | `playlists/<Name>.txt`, for a player or for everybody: `<Pack>/<Song>` lines, `---<title>` sections |
| Courses        | `courses/**/*.crs`                                                                                  |
| Scores         | `scores/local/` in a DeadSync profile                                                               |

- **The model covers all that these formats can say**, also what nobody has asked for yet. What
  we build first is another question ([ADR-0002](0002-high-level-architecture.md)). A model
  with holes is hard to extend later.
- **Keep what we do not understand.** When Grooverr edits a file, unknown lines and values stay.
  A value that we do not know, such as a new steps type
  ([research](../research/steps-type.md)), is not an error.
- When the games differ, DeadSync wins.
- Pack and song folder names stay as published.
- A mix of songs from several packs is a playlist, never an invented pack. The one
  exception is `Singles`, for songs with no known pack
  ([ADR-0009](0009-indexers.md)).
- A user can correct the name, series and year of a pack. The correction goes into `Pack.ini` in the projections, and
  never into the original. By default, the maker's values stay. The one exception is `SyncOffset` in a projection
  ([ADR-0010](0010-sync-correction.md)).
- A series is the `Series` in `Pack.ini`, or else the folder that a pack is in. DeadSync reads both
  ([research](../research/deadsync-songs.md#series)). A folder with the same name as the pack is no series.
- What a songs folder can have in it, and what the two games make of it, is in the
  [research](../research/songs-filesystem.md). A folder with only a `.dwi` or `.sma` is a song with a problem, because
  DeadSync does not read it.
- Our own formats are only the database and the API.

## Alternatives considered

### Our own metadata files beside the songs

- Only Grooverr could read them, and they could disagree with `Pack.ini`.

### Model only what we use now

- Less to design, but data that does not fit would be dropped or need a new model later.

## Consequences

- An existing `Songs/` folder can be the originals as it is ([ADR-0024](0024-inside-or-outside-the-game.md)).
- The wheel order follows the makers' titles, not a curated order.
- A change of format in DeadSync can break us. We pin the version
  ([ADR-0007](0007-build-on-deadsync.md)).
