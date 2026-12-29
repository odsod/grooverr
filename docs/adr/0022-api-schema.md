# ADR-0022: Resources of the API

## Status

Proposed

## Date

2026-12-28

## Context

- The [domain model](../domain-model.md) says what things there are. The API follows
  [AEP](../aep/README.md), which wants resources with a path and a small set of standard methods.
- The calls and fields are in the [schema](../../proto/grooverr/v1/). This ADR has the
  choices behind them.

## Decision

**Each call is a verb and a resource, such as `ListSongs`. A standard method comes first, and a
custom method only where none fits.** No call stands without a resource.

### From domain model to resources

- **An entity becomes a resource** if someone gets, lists or changes it by itself.
- **It becomes a field** if it only makes sense as part of another: the sync choice of a song or
  pack, and the page on the web that a pack or song came from.
- **A child has the path of its parent before its own**, if it cannot live without it. All other
  links are fields with a path.
- **What exists once is a singleton:** the preview of a song or release.
- **A chart is known by its content, and a song or pack by its place.** See
  [Songs and charts](#songs-and-charts).

### Resources

| Resource        | Path                                       | Standard methods                                | Custom methods                                                               |
| --------------- | ------------------------------------------ | ----------------------------------------------- | ---------------------------------------------------------------------------- |
| Series          | `series/{id}`                              | Get, List                                       |                                                                              |
| Pack            | `packs/{id}`                               | Get, List, Update, Delete                       |                                                                              |
| Song            | `packs/{id}/songs/{id}`                    | Get, List, Update, Delete                       |                                                                              |
| Chart           | `charts/{id}`                              | Get, List                                       |                                                                              |
| SongPreview     | `packs/{id}/songs/{id}/preview`            | Get                                             |                                                                              |
| Course          | `courses/{id}`                             | Get, List, Create, Update, Delete               |                                                                              |
| Library         | `libraries/{id}`                           | Get, List, Create, Delete                       | RefreshLibrary                                                               |
| Projection      | `projections/{id}`                         | Get, List, Create, Update, Delete               | RefreshProjection                                                            |
| ProjectionStats | `projections/{id}/stats`                   | Get                                             |                                                                              |
| Player          | `players/{id}`, `players/me`               | Get, List, Create, Update                       |                                                                              |
| Favorite        | `players/{id}/favorites/{id}`              | Get, List, Create, Delete, both also in a batch |                                                                              |
| Playlist        | `playlists/{id}`                           | Get, List, Create, Update, Delete               | RenamePlaylist. AddPlaylistSong and RemovePlaylistSong, both also in a batch |
| Score           | `players/{id}/scores/{id}`                 | Get, List                                       |                                                                              |
| PlayerStats     | `players/{id}/stats`                       | Get                                             |                                                                              |
| User            | `users/{id}`, `users/me`                   | Get, List, Create, Update, Delete               |                                                                              |
| UserAccess      | `users/{id}/access`                        | Get, Update                                     |                                                                              |
| ApiKey          | `users/{id}/api-keys/{id}`                 | Get, List, Create, Delete                       |                                                                              |
| Session         | `users/{id}/sessions/{id}`                 | Get, List, Create, Delete                       |                                                                              |
| Indexer         | `indexers/{id}`                            | Get, List, Update                               | TestIndexer                                                                  |
| Release         | `indexers/{id}/releases/{id}`              | Get, List                                       |                                                                              |
| ReleasePreview  | `indexers/{id}/releases/{id}/preview`      | Get                                             |                                                                              |
| Ranking         | `indexers/{id}/rankings/{id}`              | Get, List                                       |                                                                              |
| RankingEntry    | `indexers/{id}/rankings/{id}/entries/{id}` | Get, List                                       |                                                                              |
| Download        | `downloads/{id}`                           | Get, List, Create, Delete                       | RetryDownload                                                                |
| HealthIssue     | `health-issues/{id}`                       | Get, List                                       |                                                                              |
| Activity        | `activities/{id}`                          | Get, List                                       |                                                                              |

### Order

**The resources have an order, and each one refers only to those before it.** So each can be
understood, built and tested without what comes later.

`Series → Pack → Song → Chart → SongPreview → Course → Library → Projection → ProjectionStats → Player → Favorite → Playlist → Score → PlayerStats → User → UserAccess → ApiKey → Session → Indexer → Release → ReleasePreview → Ranking → RankingEntry → Download → HealthIssue → Activity`

- `mise run check` finds a link in the other direction.
- **To refer** is to have a path of the other, or a fact about it. So a song does not say which projections
  show it, who likes it, or on which playlists it is.
- **A resource can count its own contents**, such as the songs of a pack.
- **A song can name other songs**, such as its copies. The server finds them, so no client must write
  a circle.
- **The other direction is a question to the later resource.** Some more calls are the price, and we
  accept it:

| Question                                           | Call                                                    |
| -------------------------------------------------- | ------------------------------------------------------- |
| Which charts does this song have?                  | ListCharts, with the filter `in_song()`                 |
| Which songs are in a library?                      | ListSongs, with the filter `in_library()`               |
| Which songs of a pack are in a projection?         | ListSongs, with the filter `in_projection()`            |
| Who has a heart on this song?                      | ListFavorites for `players/-`, with a filter on `chart` |
| Which playlists have this song?                    | ListPlaylists, with the filter `has_song()`             |
| Which songs of a playlist are not in a projection? | ListSongs, with `in_playlist()` and `!in_projection()`  |
| Which songs of a course are not in a projection?   | ListSongs, with `in_course()` and `!in_projection()`    |
| Who has played this chart?                         | ListScores for `players/-`, with a filter on `chart`    |
| Which download brought this pack?                  | ListDownloads, with the filter `"packs/..." in packs`   |
| Who changed this projection last?                  | ListActivities, with a filter on `changes`              |

- **The one exception is a filter.** Charts that a player has not played would otherwise need all charts
  and all scores. So a filter can ask with a function, such as `played_by("players/me")`. The answer
  has nothing of it, and the messages stay free of later resources. The filter of a projection is one too, and
  can name players, playlists and courses.

AEP-121 forbids circles only for fields that a client writes. We are stricter, because a field that
only the server writes still ties the two resources together.

### Services

**Each resource has its own service with its name**, such as `Song` and `SongService`. So nobody must
guess or look up where a call is.

- A resource that is only a part of its parent is in the service of the parent: SongPreview in
  `SongService`, ReleasePreview in `ReleaseService`, PlayerStats in `PlayerService`, and ProjectionStats in `ProjectionService`.
- The comment of a service has the habits that belong to it.
- The subdomains of the [domain model](../domain-model.md) are not in the API or the code. They only help to read
  that page.

### Paths

- The name of a playlist is its file name. So to rename one is a method of its own, and gives a new
  path.
- `packs/-` as the parent means the songs of all packs. `me` and `current` stand for the user who
  calls.

### IDs

**An ID is readable, in lower-kebab-case, and never changes while the thing keeps its name.**

| Resource                    | ID                                                                 | Example                       |
| --------------------------- | ------------------------------------------------------------------ | ----------------------------- |
| Pack, Song                  | Name of the folder, and hash                                       | `get-lucky-c86adc`            |
| Series, Playlist            | Name, and hash                                                     | `not-for-me-d81123`           |
| Course                      | Name of the file, and hash of its path                             | `weekend-25014b`              |
| Score                       | Date in UTC, and hash of what and when                             | `2026-12-28-c86adc`           |
| Favorite                    | `chart-`, `pack-` or `series-`, and its ID                         | `chart-4084bc61acb512d3`      |
| Chart                       | The chart hash of GrooveStats                                      | `4084bc61acb512d3`            |
| Projection                  | Name of the folder                                                 | `arcade`                      |
| Player                      | The `Guid` of the game                                             |                               |
| ApiKey                      | Name, and hash                                                     | `laptop-agent-3f2a91`         |
| User                        | Chosen. It is the name to log in with                              | `alice`                       |
| Indexer                     | Fixed, the name of the site                                        | `stepmania-online`            |
| Library                     | Name of the folder, and hash of its full path                      | `packs-4f1c22`                |
| HealthIssue                 | Reason, and hash of the problem and its resource                   | `indexer-needs-cookie-7d1e0c` |
| Release                     | Its ID at the indexer                                              | `pack-1234`                   |
| Ranking                     | Fixed, or its ID at the site                                       | `popular-packs`               |
| RankingEntry                | Its ID at the site, the chart hash, or the name of the step artist | `304`                         |
| Download, Session, Activity | A number                                                           | `42`                          |

How an ID is made from a name:

1. Make a slug with the crate `slug`. It writes all scripts in Latin letters with the tables of
   Unidecode, the usual way to do this, and puts one `-` between words: `Человек-Клубок` gets
   `chelovek-klubok`.
2. Cut it at the last whole word within 40 characters.
3. Add `-` and the first 6 characters of the SHA-256 of the name, in Unicode form NFC. If the slug is
   empty, the hash is the ID.

- **A playlist of a player** has the hash of the `Guid` and the name, because two players can have lists with the same
  name.
- **The hash is always there.** `Sorry` and `Sorry!` in one pack need it. An ID that got a hash only
  after a clash would change when another folder comes.
- **It comes from the name alone,** or with the `Guid`, so it is the same after the index is built again. For a key
  the database keeps it.
- The slug is a help to read and not a translation. Japanese in kanji gets its Chinese sound: `東京` is
  `dong-jing`.
- A test has a list of names with their IDs, so that a new version of the crate cannot change them
  unseen.
- If two names still give the same ID, a health issue shows it and names both folders.
- A client reads an ID from an answer and does not make one. Only Favorite can be put together,
  from an ID that the client has.

### One or many

- Each batch method has a single one beside it, and works as in [ADR-0013](0013-api.md).
- **A heart is a resource.** It has an ID that a client can make itself, so that it can delete one without
  a search.
- **A song on a playlist is not.** It is a line in a list with an order, and has no identity of its
  own. So a playlist has Add and Remove (AEP-144), and Update for a new order.
- A heart on a song is a batch with one for each chart of it and of its copies ([ADR-0020](0020-duplicates.md)).

### Other custom methods

- **Rename**, **Refresh**, **Test** and **Retry** are actions. An update must not have such effects.

### What can be changed

**An agent can manage the whole catalog with the API.** The API checks what it gets, and a file does not. So what
has no method here has a reason:

| Not possible                        | Because                                                                   |
| ----------------------------------- | ------------------------------------------------------------------------- |
| Scores                              | The game writes them. A changed score is not a score                      |
| Steps, titles and audio             | A song stays as published ([ADR-0004](0004-packs-and-projections.md))     |
| Charts                              | They are the content of songs                                             |
| Delete a player                     | The scores and login keys would be gone ([ADR-0005](0005-player-data.md)) |
| Port, and all folders but libraries | They are set where the server is started ([ADR-0018](0018-deployment.md)) |

- **A course is edited like a playlist,** with the `etag` that was read. A new rule is checked before it is saved,
  because the game ignores mistakes in it ([research](../research/crs.md#mistakes-that-give-no-error)).
- **A course keeps its file name when its name changes.** Its scores belong to the path of the file.
- **A correction of a pack is in the database and in the projections.** So the original stays as published. The series is
  written as a name, because it exists only as long as a pack names it.
- **To replace a bad song** is to delete it and to download it again.

### Songs and charts

DeadSync uses both, and so do we:

| Works with  | Because                                                                       |
| ----------- | ----------------------------------------------------------------------------- |
| **A chart** | Hearts and scores: they are about steps, on every copy                        |
| **A song**  | Files, playlists, courses, projections and sync: the game reads whole folders |

- **A client searches charts to find something to play.** Level, hearts and scores are of a chart. "Not
  played, at level 5 to 8" cannot be asked about songs: a song with one played chart would be left out.
- **A chart is its content.** The path has the hash of the steps, so the same steps are one chart, with the
  same path on each server. A heart or score points at it with a path, or is unresolved if
  the catalog does not have it.
- **A song is a folder,** and its path is its place. It has no identity from its content: of 856 pairs of
  copies, 347 do not have the same charts, and 95 differ in sync
  ([research](../research/chart-hash.md#duplicates-in-a-real-library)). The game names songs by folder too.
- **A chart can be in many songs,** so it is not a child of one. `steps` has each song, with the level,
  slot and credit there, because copies can differ in them. It also covers a song that has the same
  steps two times.
- **Steps are a chart as one song has it,** with difficulty, level and credit. Upstream uses the same word:
  `Steps` in ITGmania belongs to a song, and has the hash. So `steps` is the field in a chart, a release and a preview.
- **The resources have all that the files say and the game counts,** also if no page of ours shows it yet. A page
  chooses what it shows. A field is easy to add, but agents ask questions that we do not think of. Left out, on purpose:
  - Instructions for drawing and timing: Lua, background changes, `#BPMS`, `#ATTACKS`, and `#MODS` of a course. The
    schema only says if there is Lua or an attack.
  - What follows from other fields: the radar values, the full-combo lamp, and the density of notes.
  - What is rare: a song file of its own for one chart, and `#SELECTABLE`, which DeadSync does not use.
  - The replay of a score: large, and only for the game.
  - Of a player: weight, birth year, calories and heart rate, which are private, and the options, which the game changes
    ([ADR-0005](0005-player-data.md)).
- **A step artist is a question, not a field.** Simfiles have no fixed place for it: it can be in the credit, the
  description or the chart name ([research](../research/step-artist.md)). So the steps have all three as they are, and
  the filter `has_step_artist("name")` looks in all of them. There is no resource for it: upstream has no ID or list,
  and to tell who is meant would be a guess.
- **Notes are in the steps of a preview, and not in the chart.** Their times depend on the offset and stops of the
  song, which are not in the hash. A song that an indexer offers often has no chart in the catalog, and has a preview.
- A chart has the title and artist of its first song: a list of charts can be read by itself, and sorted by them.
- **DeadSync has no hash for steps that it cannot play.** Such a chart gets a hash from grooverr, with
  `grooverr-` before it.
- A page with songs and their levels needs two calls: ListSongs, and ListCharts with
  `steps.exists(s, s.song in [...])`.

### Projections are filters

- **A projection is a setting, and its songs are the answer** ([ADR-0004](0004-packs-and-projections.md)). So there is
  no call to add a song to a projection. A client puts the song on a playlist that the filter asks for.
- To build the folder takes time, so a projection has a state, and no call waits for the files
  ([ADR-0025](0025-building-projections.md)).

### How some things work

- **Copies:** ListSongs shows copies as one song ([ADR-0020](0020-duplicates.md)), and
  `include_copies` shows each.
- **Before a removal**, a client asks who else uses the song, with the calls in [Order](#order). So no
  method needs a trial run.
- **A chart that DeadSync cannot play** is there like all others, but without numbers about its steps. DeadSync's parser leaves it out ([research](../research/steps-type.md)), so we read
  these tags ourselves.
- **Lost edits:** to write a playlist, a client must send the `etag` that it read. If the list has
  changed since then, the call fails.
- **Level and taste:** PlayerStats has them, so that nobody must read all scores to choose songs. It is not in Player,
  because it is calculated from scores and hearts, and changes with each play.
- **If a projection fits its players:** ProjectionStats has the number of songs at each level, in the same shape as the
  levels in PlayerStats. It has nothing about hearts and plays, because players come later in the order.
- **Search in indexers** is ListReleases with the parent `indexers/-`. The same in several indexers is one result,
  with the others in `copy_releases`. The answer names indexers that failed in `unreachable` (AEP-217), and
  GetIndexer says why. The ID of a release is that of the indexer, so it can be looked up later.
- **What is good** is in the rankings of the sites that say it ([ADR-0030](0030-rankings.md)). They are only to look at.
- **The songs of a pack in an indexer** are releases of their own, with the pack in `pack_release`. So a person can
  hear and get one of them.
- **A preview** has the same fields for a song and a release, so one player on the page shows both.
- **Links and uploads** become a download at once, in the same queue as releases. An upload is a normal
  HTTP call, `POST /uploads/{file_name}`, and answers with the download.
- **A download** has a state. To create it again while it is at work gives the one that exists. To delete it
  also stops it. It says which packs it filled.
- **Where a pack came from** is an address on the web in the pack, and not a link to its indexer, which comes
  later in the order.
- **Health issues** are read from the `problems` of libraries, projections, indexers, downloads, players and users when somebody
  asks, and from checks of the server itself. So there is one place to look, and no second truth.
- **Before the first user,** each call fails with the reason `NO_USER`. So a page or an agent knows what to do.
- **Login** creates a session in `users/alice`, and logout deletes `users/me/sessions/current`.
- **The `secret_value` of an API key** is in the answer of CreateApiKey, and never again.
- **`force`** is needed to delete a pack with songs, and a user with keys or sessions
  ([ADR-0013](0013-api.md)).
- **Habits**, such as the playlists `Suggestions` and `Not for me`, are in the comment of
  `PlaylistService`, where agents read them.
- **Live data:** a client asks again, every 2 s while something runs, and when its window comes to
  the front. The server sends nothing by itself.

### Libraries

**The originals can be in several folders. Each is a Library, and all together are the catalog.** Songs come from
libraries and go to projections: grooverr reads the one and writes the other.

- **It says where the files are.** A Pack or Song says what is in it. Which songs are in one
  is a question to ListSongs, with the filter `in_library()`.
- **The same pack in two libraries is one pack,** because it is known by its name. Capitals do not count. If both have the same song, that of
  the folder that was added last is used. DeadSync does the same
  ([research](../research/deadsync-songs.md#several-song-folders)).
- **Each has its own state, progress and problems,** so a disk that is not connected does not stop the others, and a
  user sees which folder has the problem. RefreshLibrary reads one again.
- **Courses, playlists and players** have one folder each, and it is no resource. These are small, so grooverr looks
  through them every 30 s, and there is no refresh for them. If one cannot be read, it is a health issue of the server.
- **To delete one is to take it out of the catalog.** No file is deleted. Its songs leave the projections, but only
  if the folder can be read at that time, because a projection never loses the last copy
  ([ADR-0004](0004-packs-and-projections.md)).
- **A download** goes to the folder that has the pack, or else to the first one that can be written.
- **No folder is in another one,** and none has the projections or `/config` in it. Else a song would be read two times.
- **Only for songs.** The game has additional folders only for them.
- They are in the database. If it is lost, an Admin adds them again, and until then the projections keep their songs.

## Alternatives considered

### Playlists under a player, and others with no parent

- The path says whose list it is. But then a playlist has two forms of path, a `parent` that can be missing, which AEP
  does not have, and no simple call for all that the game shows a player. A list can exist without a player, so the
  player is a field, as in User.

### RootFolder and Source as names

- `RootFolder` is the word of Sonarr for a library. But the folder is only a property of it, "root" does not say what is
  in it, and the name hides that a projection is the opposite.
- `Source` for a site that offers songs, or for a folder with originals. It can mean both, so it is clear for neither.
  `Indexer` is the word of the arr apps, as Release is. The page can say "sites".
- In Jellyfin, libraries are kept apart. Here they are not, so the comment of the resource says it.

### The catalog as a resource

- One call for all totals, and one refresh for all libraries. But it had nothing of its own: lists have a `total_size`,
  and state, progress and problems belong to a library. So it was not clear what it was for.

### A resource for settings

- Other servers have one. But the port and most folders are needed before the server starts, and all else is
  a resource already. If a real setting comes, it gets one.

### Origin as a resource, or an indexer in each pack

- A pack would know about indexers, against the order. A list of downloads can answer it.

### One service for each subdomain

- Four services show the parts of grooverr. But a caller must know that a score belongs to Players, the
  files get long, and health issues fit nowhere.

### Packs that are not downloaded yet, in place of releases

- One type less. But the path of a pack is its folder, which nobody knows before the download. Two indexers can offer the
  same pack with other facts, and each use of a pack would need an exception for one that is not there.
- `Release` is the word of the arr apps for what an indexer offers ([ADR-0008](0008-benchmark-with-the-arr-stack.md)).

### One preview for songs and releases

- They have the same fields. But one resource with two kinds of path, in a service of its own, is not
  simpler than two that belong to their parents.

### Links in both directions

- One call for a song shows its hearts, playlists and projections. But then the catalog knows about players,
  each new resource changes the old ones, and a song is out of date when somebody else sets a heart.

### Charts as a list in each song

- One call gives a song with all its levels. But a filter then finds songs and not charts, so the most
  common question, what to play next, has no exact answer.

### Notes in the chart, with a view that leaves them out

- A list of charts stays short, and an agent gets the notes of one chart (AEP-157). But the times need a song, and a
  song that an indexer offers has no chart to read. Notes in beats can be added to the chart if somebody needs them.

### A chart as a child of its song

- `packs/{id}/songs/{id}/charts/{id}` has one level and one credit, and says which file it is. But the
  same steps then have several paths, so hearts and scores need the hash as a second way to name a chart.

### Songs that belong to several packs

- One song for all copies is how a person thinks. But copies differ, and the groups change when a pack
  comes or goes, so the ID would not be stable. `copy_songs` connects them.

### Songs of a projection as resources

- One call adds or hides one song. But then a projection has two truths, the filter and what was done by hand,
  and needs a list of exceptions. A playlist is that list already.

### Add and Remove for all sets, with songs, packs and hashes in one list

- One call adds a pack, or a heart to a whole song. But it needs its own form of answer, and hides
  that a heart is a thing with a path.

### Batches with a list of things

- `favorites` in place of `requests` gives the parent only once, so it cannot differ, and a call is
  about a third shorter. But [AIP](../research/aip.md) has `requests`, and there an item is the same as a
  single call, also when that gets a new option. To change this is easy only while the project is unstable.

### Favorites as a built-in playlist

- One thing less, and to a person both are lists of songs. But a heart is on a chart, a pack or a
  series, all copies of a song share it, and it has no order. The game keeps it in files of its own
  and changes it too. The playlist would need an exception for each of these.

### Folder names as IDs

- They contain spaces, `#`, `/` in encoded form and other signs that break links. Our IDs keep the
  readable part.

### Only a hash as ID

- Shorter, but an agent or a person cannot see what a path is, and does not notice a wrong one.

### Messages from the server

- Progress shows at once, but it needs code for connections on both sides. It can be added
  later without changing the rest.

## Consequences

- An agent that knows AEP can guess most calls.
- An agent suggests songs with a few calls: get the player, list songs, add to a playlist.
- Progress can be 2 s old.
- A renamed folder gets a new ID, and old links to it break.
