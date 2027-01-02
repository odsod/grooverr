---
status: accepted
date: 2026-12-28
---

# ADR-0022: Resources of the API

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
- **It becomes a field** if it only makes sense as part of another: the sync of a song or
  pack, and the page on the web that a pack or song came from.
- **A child has the path of its parent before its own**, if it cannot live without it. All other
  links are fields with a path.
- **A child has a field with the path of its parent too,** such as `GameProfile.game`, as each other link has one. It repeats the start of the `path`, but nobody must take a
  path apart, and a list over all parents can be filtered by it. Only the direct parent has one.
- **What exists once is a singleton:** the library, and the preview of a song or release.
- **A chart is known by its content, and a song or pack by its place.** See
  [Songs and charts](#songs-and-charts).

### Resources

| Resource       | Path                                  | Standard methods                                | Custom methods                                                               |
| -------------- | ------------------------------------- | ----------------------------------------------- | ---------------------------------------------------------------------------- |
| SongFolder     | `song-folders/{id}`                   | Get, List, Create, Update, Delete               | DetectSongFolders, RefreshSongFolder                                         |
| Series         | `series/{id}`                         | Get, List                                       | OrderSeries                                                                  |
| Pack           | `packs/{id}`                          | Get, List, Update, Delete                       | UploadPackBanner, ConvertPack. RestorePack and Update, both also in a batch  |
| Song           | `packs/{id}/songs/{id}`               | Get, List, Update, Delete                       | ConvertSong. RestoreSong and Update, both also in a batch                    |
| Chart          | `charts/{id}`                         | Get, List                                       |                                                                              |
| SongPreview    | `packs/{id}/songs/{id}/preview`       | Get                                             |                                                                              |
| Game           | `games/{id}`                          | Get, List, Create, Update, Delete               | DetectGames                                                                  |
| GameProfile    | `games/{id}/profiles/{id}`            | Get, List, Update                               |                                                                              |
| Course         | `courses/{id}`                        | Get, List, Create, Update, Delete               |                                                                              |
| Library        | `library`                             | Get, Update                                     | PurgeLibraryVideos                                                           |
| Player         | `players/{id}`, `players/me`          | Get, List, Create, Update                       |                                                                              |
| Favorite       | `players/{id}/favorites/{id}`         | Get, List, Create, Delete, both also in a batch |                                                                              |
| Playlist       | `playlists/{id}`                      | Get, List, Create, Update, Delete               | RenamePlaylist. AddPlaylistSong and RemovePlaylistSong, both also in a batch |
| Play           | `players/{id}/plays/{id}`             | Get, List, Delete                               |                                                                              |
| PlayerStats    | `players/{id}/stats`                  | Get                                             |                                                                              |
| User           | `users/{id}`, `users/me`              | Get, List, Create, Update, Delete               |                                                                              |
| UserAccess     | `users/{id}/access`                   | Get, Update                                     |                                                                              |
| ApiKey         | `users/{id}/api-keys/{id}`            | Get, List, Create, Delete                       |                                                                              |
| Session        | `users/{id}/sessions/{id}`            | Get, List, Create, Delete                       |                                                                              |
| Site           | `sites/{id}`                          | Get, List, Update                               | TestSite, RefreshSite. Update also in a batch                                |
| SiteProfile    | `sites/{id}/profiles/{id}`            | Get, List, Update                               | RefreshSiteProfile                                                           |
| SitePlay       | `sites/{id}/profiles/{id}/plays/{id}` | Get, List                                       |                                                                              |
| Release        | `sites/{id}/releases/{id}`            | Get, List                                       |                                                                              |
| ReleasePreview | `sites/{id}/releases/{id}/preview`    | Get                                             |                                                                              |
| Publication    | `publications/{id}`                   | Get, List                                       | LinkPublication                                                              |
| Download       | `downloads/{id}`                      | Get, List, Create, Delete                       | RetryDownload. Create also in a batch                                        |
| HealthIssue    | `health-issues/{id}`                  | Get, List                                       |                                                                              |
| Job            | `jobs/{id}`                           | Get, List                                       |                                                                              |
| Activity       | `activities/{id}`                     | Get, List                                       |                                                                              |

### Order

**The resources have an order, and each one refers only to those before it.** So each can be
understood, built and tested without what comes later.

`Event → StepArtist → SongFolder → Series → Pack → Song → Chart → SongPreview → Game → Course → Library → Site → SiteProfile → Player → GameProfile → Favorite → Playlist → Play → PlayerStats → User → UserAccess → ApiKey → Session → Release → ReleasePreview → Publication → PublicationSong → PublicationStats → SitePlay → Download → HealthIssue → Job → Activity`

- `mise run check` finds a link in the other direction.
- **To refer** is to have a path of the other, or a fact about it. So a song does not say who likes it, or on which playlists it is.
- **A resource can count its own contents**, such as the songs of a pack, **and the publications that name it**, as Event and StepArtist do. A number names nothing, and
  without it a list of hundreds would need a call for each line.
- **A chart, a song and a pack count their plays** in `play_count`, so that their lists sort and filter by it. It is for all players together, and says
  nothing of who played. A play of a course counts only for the course. A chart has one number, also if several packs have it, and a song or a pack adds up its
  different charts.
- **A song says the format of its music** in `audio_format`, with a value of its own for a format that Grooverr does not know. That is not the same as no music, which is not set.
  `audio_bitrate_kbps` is the average: the size of the file by its length. To read it from each packet would need all of the file, and says nothing more that helps.
- **A song says the format of its simfile** in `simfile_format`: the one file that is read. It is on the song and not on the chart, because the same chart can be in an `.sm` and in an
  `.ssc`. The database makes it from the name of the file, as DeadSync does, so it is always set, also for a song that cannot be read.
- **A number is on the resource if lists sort, filter or compare by it, and no site must be asked for it.** All else is in a singleton, such as
  `publications/{id}/stats`, which asks a site.
- **A song can name other songs**, such as its copies. The server finds them, so no client must write
  a circle.
- **The other direction is a question to the later resource.** Some more calls are the price, and we
  accept it:

| Question                                   | Call                                                      |
| ------------------------------------------ | --------------------------------------------------------- |
| Which charts does this song have?          | ListCharts, with the filter `in_song()`                   |
| Which game profiles does this player have? | ListGameProfiles for `games/-`, with a filter on `player` |
| Who has a heart on this song?              | ListFavorites for `players/-`, with a filter on `chart`   |
| Which playlists have this song?            | ListPlaylists, with the filter `has_song()`               |
| Who has played this chart?                 | ListPlays for `players/-`, with a filter on `chart`       |
| Which download brought this pack?          | ListDownloads, with the filter `"packs/..." in packs`     |
| Who changed this pack last?                | ListActivities, with a filter on `changes`                |

- **The one exception is a filter.** Charts that a player has not played would otherwise need all charts
  and all plays. So a filter can ask with a function, such as `played_by("players/me")`. The answer
  has nothing of it, and the messages stay free of later resources.

AEP-121 forbids circles only for fields that a client writes. We are stricter, because a field that
only the server writes still ties the two resources together.

### Services

**Each resource has its own service with its name**, such as `Song` and `SongService`. So nobody must
guess or look up where a call is.

- A resource that is only a part of its parent is in the service of the parent: SongPreview in
  `SongService`, ReleasePreview in `ReleaseService`, and PlayerStats in `PlayerService`.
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

| Resource                                        | ID                                                                             | Example                   |
| ----------------------------------------------- | ------------------------------------------------------------------------------ | ------------------------- |
| Pack                                            | Name of the folder, and hash of it and the song folder                         | `itl-online-2024-e29c1c`  |
| Song                                            | Name of the folder, and hash                                                   | `get-lucky-c86adc`        |
| Series, Playlist                                | Name, and hash                                                                 | `not-for-me-d81123`       |
| Course                                          | Name of the file, and hash of its path and the game                            | `weekend-25014b`          |
| Play                                            | Date in UTC, and hash of what and when                                         | `2026-12-28-83d347baf304` |
| Favorite                                        | `chart-`, `pack-` or `series-`, and its ID                                     | `chart-4084bc61acb512d3`  |
| Chart                                           | The chart hash of GrooveStats                                                  | `4084bc61acb512d3`        |
| GameProfile                                     | The `Guid` of the game                                                         |                           |
| Player                                          | The `Guid` of its first profile                                                |                           |
| SongFolder, Game                                | Name at the start, and hash                                                    | `deadsync-dev-91c2aa`     |
| ApiKey                                          | Name, and hash                                                                 | `laptop-agent-3f2a91`     |
| User                                            | Chosen. It is the name to log in with                                          | `alice`                   |
| Site                                            | Fixed, the name of the site                                                    | `stepmania-online`        |
| HealthIssue                                     | Reason, and hash of the problem and its resource                               | `site-changed-7d1e0c`     |
| SiteProfile, SitePlay                           | Its ID at the site                                                             |                           |
| Release                                         | Its ID at the site                                                             | `pack-1234`               |
| Event, StepArtist, Publication, PublicationSong | The slug of the name alone ([ADR-0037](0037-one-catalogue.md#one-way-to-join)) | `g-rosewood`              |
| Download, Session, Job, Activity                | A number                                                                       | `42`                      |

How an ID is made from a name:

1. Make a slug with the crate `slug`. It writes all scripts in Latin letters with the tables of
   Unidecode, the usual way to do this, and puts one `-` between words: `Человек-Клубок` gets
   `chelovek-klubok`.
2. Cut it at the last whole word within 40 characters.
3. Add `-` and the first 6 characters of the SHA-256 of the name, in Unicode form NFC. If the slug is
   empty, the hash is the ID.

- **A playlist** has the hash of its game, the `Guid` if it is of a player, and the name, because two players or two games can have lists with the same
  name.
- **A play has 12 characters of its hash.** A site can bring years of them, and two of one day with the same ID would stop the whole reading.
- **The hash is always there.** `Sorry` and `Sorry!` in one pack need it. An ID that got a hash only
  after a clash would change when another folder comes.
- **It comes from the name alone,** or with the `Guid`, so it is the same after the index is built again. For a key,
  a game and a song folder the database keeps it.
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
- **A series is not a resource that a client makes.** It is a name that packs share, so to put packs into one is BatchUpdatePacks. A CreateSeries
  would have nothing to save.
- A heart on a song is a batch with one for each chart of it and of its copies ([ADR-0020](0020-duplicates.md)).

### Which methods have a batch

**A method has a batch if one task often changes many things, and all or nothing can be kept.**

| Batch                                | The task                                                |
| ------------------------------------ | ------------------------------------------------------- |
| BatchUpdatePacks                     | Put packs into series, with an order in each            |
| BatchUpdateSongs                     | Correct the sync of all songs of a pack                 |
| BatchRestorePacks, BatchRestoreSongs | Take a batch back                                       |
| BatchCreateDownloads                 | Get all packs of an event                               |
| BatchUpdateSites                     | A new order of the sites, never saved only in part      |
| Those of Favorite and Playlist       | A heart on all charts of a song, a search to a playlist |

These have none:

- **DeletePack, DeleteSong and DeletePlay.** Deleted files cannot be put back, so a batch that fails in the middle could not keep its promise.
- **Get** (AEP-231). A list with a `filter` gives whole resources, so nobody calls Get for each.
- **RetryDownload, TestSite and RefreshSite.** Each is about one site or file that fails by itself, so there is no all or nothing.
- **ConvertPack and ConvertSong.** A pack is the batch of its songs, and it converts what it can, so there is no all or nothing.
- **UploadPackBanner.** Each has an image of its own, and a call has a size limit.
- **Users, keys, courses and playlists.** A person makes one at a time.

### Other custom methods

- **Rename**, **Refresh**, **Test**, **Retry**, **Convert** and **Restore** are actions. An update must not have such effects.
- **Purge deletes many files that are no resources,** and answers with the resource that had them ([ADR-0056](0056-videos.md)).
- **OrderSeries is on the whole collection,** because the place of one series is only its place among the others
  ([ADR-0034](0034-order-of-the-series.md)).
- **UploadPackBanner and not a field:** `banner_url` says where to read the image, and what is written is the image itself. It is in the call,
  because an address that the server reads could be one inside the network of its owner.

### What can be changed

**An agent can manage the whole library with the API.** The API checks what it gets, and a file does not. So what
has no method here has a reason:

| Not possible            | Because                                                                                            |
| ----------------------- | -------------------------------------------------------------------------------------------------- |
| Change a play           | The game writes them. A changed play is not a play                                                 |
| Steps, titles and audio | They are the work of the maker. Only the sync can be corrected ([ADR-0051](0051-measured-sync.md)) |
| Charts                  | They are the content of songs                                                                      |
| Delete a player         | The scores and login keys would be gone ([ADR-0005](0005-player-data.md))                          |
| Port, and all folders   | They are set where the server is started ([ADR-0018](0018-deployment.md))                          |

- **A course is edited like a playlist,** with the `etag` that was read. A new rule is checked before it is saved,
  because the game ignores mistakes in it ([research](../research/crs.md#mistakes-that-give-no-error)).
- **A course keeps its file name when its name changes.** Its plays belong to the path of the file.
- **A correction of a pack is in its files,** and `corrected` says that there is an original to go back to
  ([ADR-0004](0004-original-files.md)). The series is written as a name, because it exists only as long as a pack names it. The number for its
  place is not a part of it ([ADR-0034](0034-order-of-the-series.md)).
- **To replace a bad song** is to delete it and to download it again.

### Plays and scores

- **A Play is one time that somebody danced a chart or a course,** passed or failed. A score is a percentage that is worked out from it, so a play has several: ITG, EX and hard EX.
- [ArrowCloud](../research/play-and-score.md) uses the two words in the same way. DeadSync calls its files scores, and so do we when we mean the files.
- The place in the web page is called Scores, because that is what people look for.

### Songs and charts

DeadSync uses both, and so do we:

| Works with  | Because                                                          |
| ----------- | ---------------------------------------------------------------- |
| **A chart** | Hearts and plays: they are about steps, on every copy            |
| **A song**  | Files, playlists, courses and sync: the game reads whole folders |

- **A client searches charts to find something to play.** Level, hearts and plays are of a chart. "Not
  played, at level 5 to 8" cannot be asked about songs: a song with one played chart would be left out.
- **A chart is its content.** The path has the hash of the steps, so the same steps are one chart, with the
  same path on each server. A heart or play points at it with a path, or is unresolved if
  the library does not have it.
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
  - The replay of a play: large, and only for the game.
  - Of a player: weight, birth year, calories and heart rate, which are private, and the options, which the game changes
    ([ADR-0005](0005-player-data.md)).
- **The text about a step artist stays as it is.** Simfiles have no fixed place for it: it can be in the credit, the
  description or the chart name ([research](../research/step-artist.md)). So the steps have all three as they are, and
  the filter `has_step_artist("name")` looks in all of them. Who is meant: see
  [ADR-0039](0039-step-artists.md).
- **Notes are in the steps of a preview, and not in the chart.** Their times depend on the offset and stops of the
  song, which are not in the hash. A song that a site offers often has no chart in the library, and has a preview.
- A chart has the title and artist of its first song: a list of charts can be read by itself, and sorted by them.
- **DeadSync has no hash for steps that it cannot play.** Such a chart gets a hash from Grooverr, with
  `grooverr-` before it.
- A page with songs and their levels needs two calls: ListSongs, and ListCharts with
  `steps.exists(s, s.song in [...])`.

### How some things work

- **Copies:** ListSongs shows copies as one song ([ADR-0020](0020-duplicates.md)), and
  `include_copies` shows each.
- **Before a removal**, a client asks who else uses the song, with the calls in [Order](#order). So no
  method needs a trial run.
- **A chart that DeadSync cannot play** is there like all others, but without numbers about its steps. DeadSync's parser leaves it out ([research](../research/steps-type.md)), so we read
  these tags ourselves.
- **Lost edits:** to write a playlist, a client must send the `etag` that it read. If the list has
  changed since then, the call fails.
- **Level and taste:** PlayerStats has them, so that nobody must read all plays to choose songs. It is not in Player,
  because it is calculated from plays and hearts, and changes with each play.
- **Search on sites** is ListReleases with the parent `sites/-`. The answer names sites that failed in
  `unreachable` (AEP-217), and GetSite says why. The ID of a release is that of the site, so it can be looked up
  later. Discover searches the catalogue ([ADR-0037](0037-one-catalogue.md)).
- **What a site measures** is in fields with the name of the site ([ADR-0042](0042-numbers-of-sites.md)).
- **The songs of a pack on a site** are releases of their own, with the pack in `pack_release`. So a person can
  hear and get one of them.
- **A preview** has the same fields for a song and a release, so one player on the page shows both.
- **Links and uploads** become a download at once, in the same queue as releases. An upload is a normal
  HTTP call, `POST /uploads/{file_name}?song_folder=...`, and answers with the download.
- **`CREATING` and `INITIALIZING` are two states:**
  - `CREATING`: the thing itself is being made, and does not exist yet.
  - `INITIALIZING`: the thing exists already, and Grooverr reads it for the first time to fill the resource. Nothing is made. So it is for a song folder, a site and a profile of a site.
  - [AEP-216](../aep/0216-states.md) has only `CREATING`, which would say that Grooverr makes the folder. No resource needs `CREATING` now.
- **A download** has a state. To create it again while it is at work gives the one that exists. To delete it
  also stops it. It says which packs it filled.
- **Where a pack came from** is an address on the web in the pack, and not a link to its site, which comes
  later in the order.
- **Health issues** are read from the `problems` of song folders, packs, games, profiles, sites, downloads and users when
  somebody asks, and from checks of the server itself. So there is one place to look, and no second truth.
- **Before the first user,** each call fails with the reason `NO_USER`. So a page or an agent knows what to do.
- **Login** creates a session in `users/alice`, and logout deletes `users/me/sessions/current`.
- **The `secret_value` of an API key** is in the answer of CreateApiKey, and never again.
- **`force`** is needed to delete a pack with songs, a game with profiles, and a user with keys or sessions
  ([ADR-0013](0013-api.md)).
- **Habits**, such as the playlists `Suggestions` and `Not for me`, are in the comment of
  `PlaylistService`, where agents read them.
- **Live data:** a client asks again, every 2 s while something runs, and when its window comes to
  the front. The server sends nothing by itself.

### The library

- **The library is all packs of all song folders,** and it is one resource, `library`. It has the totals, and what Grooverr does with all songs.
- **Where the packs are is a SongFolder, and where the players, courses and playlists are is a Game** ([ADR-0056](0056-games-and-song-folders.md)).
- **DeadSync has rules for a pack that is there two times in one song folder,** and Grooverr uses its code. Two folders whose names differ only in capitals are one
  pack. A pack in two series is not used, and that is a health issue.

## Alternatives considered

### Playlists under a player, and others with no parent

- The path says whose list it is. But then a playlist has two forms of path, a `parent` that can be missing, which AEP
  does not have, and no simple call for all that the game shows a player. A list can exist without a player, so the
  player is a field, as in User.

### `Source` as a name for a site that offers songs

- It can mean a site or a place with packs, so it is clear for neither. The word is `Site`, as
  [ADR-0051](0051-one-word-for-a-site.md) says.

### A resource for settings

- Other servers have one. But the port and the two folders of the server are needed before it starts, and all else is
  a resource already. If a real setting comes, it gets one.

### Origin as a resource, or a site in each pack

- A pack would know about sites, against the order. A list of downloads can answer it.

### One service for each subdomain

- Four services show the parts of Grooverr. But a caller must know that a play belongs to Players, the
  files get long, and health issues fit nowhere.

### Packs that are not downloaded yet, in place of releases

- One type less. But the path of a pack is its folder, which nobody knows before the download. Two sites can offer the
  same pack with other facts, and each use of a pack would need an exception for one that is not there.
- `Release` is the word of the arr apps for what a site offers ([ADR-0008](0008-benchmark-with-the-arr-stack.md)).

### One preview for songs and releases

- They have the same fields. But one resource with two kinds of path, in a service of its own, is not
  simpler than two that belong to their parents.

### Links in both directions

- One call for a song shows its hearts and playlists. But then the library knows about players,
  each new resource changes the old ones, and a song is out of date when somebody else sets a heart.

### Charts as a list in each song

- One call gives a song with all its levels. But a filter then finds songs and not charts, so the most
  common question, what to play next, has no exact answer.

### Notes in the chart, with a view that leaves them out

- A list of charts stays short, and an agent gets the notes of one chart (AEP-157). But the times need a song, and a
  song that a site offers has no chart to read. Notes in beats can be added to the chart if somebody needs them.

### A chart as a child of its song

- `packs/{id}/songs/{id}/charts/{id}` has one level and one credit, and says which file it is. But the
  same steps then have several paths, so hearts and plays need the hash as a second way to name a chart.

### Songs that belong to several packs

- One song for all copies is how a person thinks. But copies differ, and the groups change when a pack
  comes or goes, so the ID would not be stable. `copy_songs` connects them.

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
