---
status: accepted
date: 2026-12-30
---

# ADR-0037: One catalogue of publications

## Context

- A person asks what there is, and what is good. Discover answers for each site by itself, and the sites mostly have the same packs.
- What makes a pack interesting is spread too: one site has the file, another the levels, another how often it is played.
- [Sonarr](../research/sonarr.md) and Radarr have one catalogue of series and movies. A release is what one tracker offers of them. They fill the catalogue from a
  database that others keep. There is none for packs.

## Decision

### Three layers

| Layer              | Is                                            | Resource                                    |
| ------------------ | --------------------------------------------- | ------------------------------------------- |
| Saved answer       | What a site sent, as its reader understood it | None                                        |
| What one site says | A file that it offers                         | `Release`, below its site                   |
| **Catalogue**      | A pack or a song, joined from all sites       | **`Publication`** and **`PublicationSong`** |

- **A publication is a pack as its makers published it.** A release is what one site offers of it, and a pack is what the library has. A person only reads "pack".
- **The catalogue is worked out from the saved answers,** and can be made again at any time. Nobody edits it.
- Paths: `publications/{id}` and `publications/{id}/songs/{id}`. `pack` and `song` say what the library has.
- **Discover and agents use the catalogue.** Its releases come best first, so to get something, a client gives the first one to
  CreateDownload.
- **A pack is in the catalogue if at least one site offers it.** A site that only ranks adds facts, and no packs. So there is no list of wanted packs: what is in the
  catalogue can be got, or has a link for a person to follow.
- A new site needs only its reader.

### One way to join

Publications, [events](0038-events.md) and [step artists](0039-step-artists.md) follow the same rules:

- **The name is the identity, and the ID is its slug:** `G. Rosewood` is `g-rosewood`. Names with the same slug are the same thing. So case, signs and accents do not
  count, and spaces do. A name of only signs has its hash.
- The slug has no hash behind it and is not cut, as other IDs are ([ADR-0022](0022-api-schema.md#ids)): two spellings must give one ID.
- **They are worked out from saved answers,** and nobody edits what the sites say.
- **The library links to them,** and is never changed by them. The link is made at each read, by the name.
- **What the sites lack or get wrong is a short list in this repo,** put on top of the answers. A kind gets such a list only when it needs one.

### The release of a pack

A name says what a pack is, and not which copy of it the library has. So a publication has a second link to the library, `pack_release`: the release that the files of the pack
are from. It is on the publication and not on the pack, because a pack comes before a release in the [order](0022-api-schema.md#order). This one is explicit:

- **Grooverr never guesses it.** It is not set until a download or a person sets it.
- A download of a pack sets it. A download of one song sets it if the pack has none yet: to the pack that the song is offered in.
- An Editor sets, changes or clears it with LinkPublication, only to one of its `releases`. That changes no file.
- **To complete a pack is to download its `pack_release`.** The link says if songs are missing: a release with more songs than the pack makes it `incomplete`. A
  download of the whole release makes it complete, also if the site counts another number of songs.
- **Two copies never mix.** A pack release goes into a pack that is there only if its archive has all songs of that pack, by the names of their folders. Else
  the download fails and says so, because one song can have two folder names, and the pack would have it twice.
- The link stays if the site no longer offers the release.

### Three kinds of facts

| Kind                    | Such as                                                            | Rule                                                                       |
| ----------------------- | ------------------------------------------------------------------ | -------------------------------------------------------------------------- |
| Of the pack or song     | Name, number of songs, levels, step artists, artist, length, tempo | One value: that of the first site that knows it, in the order of the Admin |
| Of the copy on one site | Size, page, date, if it has a file                                 | Stays in the release                                                       |
| Measured by one site    | Score, plays, players, downloads                                   | A field with the name of the site: [ADR-0042](0042-numbers-of-sites.md)    |

- **Unknown is not zero.** A fact that no site has is not set, and a filter on it does not match.
- **The publication has the size of its first release** as `size_bytes`, because that is the one to download. So a list of packs can be filtered by what fits, without a call
  for each pack.
- **The date is the earliest that any site says.** Some sites give the day of their last change, and then an old pack looks new.

### What is known of the songs

- **ArrowCloud gives the songs of all of its packs,** with each chart and its level, in the answer that is read for the hashes. So these are known before anybody opens a pack.
- **StepManiaOnline says the lowest and highest level of each song, and how many charts a pack has at each level,** but only on the page of the pack. So they are known when somebody has opened it.
  Its counts are of all steps types together. They are used only if all charts have one type.
- The other songs are those that a search found.
- **`songs_known` says if the songs of a pack are known.** To read the pages of 10,000 packs only for this would load the sites, and most of these packs nobody opens.

### What is played now

- See [ADR-0042](0042-numbers-of-sites.md). A list can be sorted by each of these numbers, with those that are not known at the end.
- Only pads are counted now, because ArrowCloud is the only site that says plays of a week.

### Tags

- **`tags` has the words that sites use for a pack,** such as `technical`, `stream`, `tournament`. They come from ITGdb and the spreadsheet of the community.
- **Text, and no enum:** the sites own the words, and a new one must not need a new version of Grooverr.
- All sources together, in one spelling: `All Around` is `all-around`. A short list in the repo has the words that mean others: `technical-stamina` is
  `technical` and `stream`.
- What it costs: a filter with a wrong word finds nothing, and gives no error.

### The library shows what the sites know

- **Nobody does anything for it.** A pack that was in the library before has its tags and its event at the next read, and keeps them when the sites are down.
- **A pack of the library is a publication by its name alone.** Somebody can remove a song, and it is still that pack. The number of songs decides only
  between two publications of one name.
- `Pack` has what a person filters by: `event` and `tags`. For all else, a client asks for the publication with `pack == "packs/..."`.
- Nothing of it is written into the files.

### When two are the same

- **Packs: the same name.** If the numbers of songs differ, it is still one pack, and each release shows its own.
- If one site has two packs of one slug, the exact name tells them apart, and then the number of songs. If neither can, they stay two. The
  second then has a hash of its release behind the slug.
- **Songs: in the same pack, the same title.** Sites write an artist in several ways, or leave it out. The artist only tells two songs apart if one site has both.
- The same song in two packs is two songs, because the charts often differ.

### No database stands behind it

Sonarr gets the identity, the facts and the full list from one database. Here they come from the sites that are on.

- **The ID of a publication comes from its name,** and changes with it. So nothing that Grooverr saves points to a publication: a download points to a release, and a
  pack of the library to the page that it came from.
- **What each site says stays visible in its release.** So a wrong match can be seen.
- **The last full list of a site stays until a newer one replaces it,** and is not deleted after 30 days as other answers are. So a site that is down for long takes no
  packs away. One that an Admin turns off does.

### Songs

- **Each song is in a pack.**
- **All packs are in the catalogue, but not all songs.** A song is there if it is in a list of a site, in a search, in a pack of ArrowCloud, or in a pack that somebody opened. To read each pack
  is too much for the sites.
- A song comes from its own file, or out of the archive of its pack. The client does not see a difference.

### The pack that a song is from

- **A song of the library names the packs that have the same chart, by the hash of its charts, and never by its title.** The same music can have
  another title in a folder of one's own, and two songs with one title can have other charts.
- **Only ArrowCloud gives the hashes of a pack now, from `/simfiles?packId=<id>`.** The list of its packs and their `updatedAt` comes from the
  answer that its full list already gets, and is not asked again. The songs of a pack are read only when its `updatedAt` is not the one that
  was saved. Each pack is saved as `charts:<id>`, with its `updatedAt` and, for each song, only its title, artist and charts. A pack that the list no longer has loses its
  answer.
- The table is made again with the publications. So is a second one, with the songs of the catalogue that have each chart. It uses the same join as ListPublicationSongs, so both say the
  same path. A play of a site finds its song there ([ADR-0046](0046-players-of-sites.md#the-catalogue)).
- **The API has no new field for it.** `Song` comes before `Publication` in the order of resources (ADR-0022). A client asks with a filter:
  `ListPublications` has `has_song("packs/.../songs/...")`, and `ListSongs` has `in_publication("publications/...")`.
- Without an order, `has_song()` gives the oldest `publish_time` first, because that is most likely the original pack. A date that no site
  knows comes last. The page calls it "Found in", because the original is a guess.
- **What it leaves out:** packs that ArrowCloud does not have. A song that moves to another pack, or gets other charts, is known after the
  next reading of that pack.

### Filter and sort

- By site: `"sites/arrowcloud" in sites`. By library: `pack == null`.
- By event and by step artist, as in the library.
- By level: `chart_count(9, 11) >= 10` finds packs with at least 10 charts at the levels 9 to 11.
- By name, date, number of songs, or a number of one site.
- Songs by [their own plays](#plays-of-a-song). `!repeat` leaves out a song that a more played pack has too.

### Plays of a chart

- **`publications/{id}/stats` is a singleton,** asked when somebody opens a pack. For each site that has them, it has the plays and the number of
  players of each chart in the last 7 days. The numbers of two sites stay apart.
- [ArrowCloud](../research/arrowcloud.md) has no such count, but a list of plays. Grooverr reads at most 10,000. A pack with more is counted over a shorter time, and
  `start_time` says since when.
- What Grooverr can save about a player that a user chose: see [ADR-0046](0046-players-of-sites.md#what-may-be-saved). **Here Grooverr counts and forgets:** no name, ID or score of a
  player is saved, logged or in an answer.

### Plays of a song

- **`PublicationSong.arrowcloud_weekly_play_count` is the sum of the plays of its charts in 7 days.** No site ranks songs by plays, so Grooverr counts them from the same lists.
- **The background reads the plays of each pack that was played this week,** the most played pack first, and each pack again after a week. What is popular changes
  slowly, and each reading is large. The charts and the plays of one pack are read together, so the popular songs are there minutes after the first start.
- **One total for each chart is saved,** and a new reading replaces the old one. There is no table of plays, no trend, and no number of players of a song.
- Not set means that nobody counted its pack. Zero means that nobody played it.
- **A song can be in several packs.** The site does not say from which of them somebody played it, so each has all plays. `other_publications` names the others, and `repeat`
  says that a more played one has it.

### Reading the sites

- **Grooverr reads the full list of packs of each site that is on once a day,** in the background, within the limits of [ADR-0009](0009-sites.md#access-and-load). Until now it did so
  only when somebody looked.
- **Each site has a worker of its own,** and one more works out the catalogue when an answer has changed ([ADR-0028](0028-background-work.md)). It waits a
  little after each time, so that many new answers lead to few rounds.
- **A list is due** if there is none, if it is older than a day, or if somebody asked to look again. The songs of a pack are due when the site says that the pack
  changed.
- So [ITGdb](../research/itgdb.md) is in the catalogue like the others. Its list is dozens of pages, and nobody waits for it.
- A site that is down keeps its old answer, and is named.

### If the catalogue is complete

On a new server, the first list of a slow site takes minutes. Until then the catalogue looks complete, and a client that trusts it drops good packs because their levels are not known.

- **The state of the site says it.** `INITIALIZING` is a site that is on and works, but whose lists are not all in the catalogue: at the first start, and after it was turned on. `Library` has
  the same state. If the site fails before that, it is `SUSPENDED` or `FAILED`.
- **`UPDATING` is a site that somebody asked to read again,** until the catalogue has the new lists. The last ones are complete, so a client can go on. It waits only if the person wants
  what is new.
- **The answer names the site in `unreachable`** (AEP-217), so that a client sees that something is missing. Its state says why: `SUSPENDED` and `FAILED` are down, and `INITIALIZING` and `UPDATING` are read now.
- **The daily reading shows nowhere:** the site stays `ACTIVE` and is not named, because its last lists are complete and nobody waits for the new ones.
- **What counts is the catalogue, and not the saved answers.** Each time that the catalogue is made, it notes how old the lists in it are. So nothing is called complete in the time between a new answer and
  the next round.
- **Only the lists count,** and not the songs of each pack, which take hours. `songs_known` says it for each pack.
- With `GROOVERR_CATALOGUE=off` nothing is read, so no site is `INITIALIZING` or `UPDATING`, and `unreachable` has only those that failed in the call itself.

## Alternatives considered

### Move `Release` out of its site, and list its sources

- One resource less. But the word then means something else than in Sonarr and Prowlarr, and what a single site says has no place of its own.

### One `Pack` for the library and the catalogue, as Radarr has one movie

- A pack of the library is a folder that a person corrects. One of the catalogue is a claim of a site. Joined, a wrong name on a site could change what the library
  shows.

### One site decides, and others only fill gaps

- No site has all: the largest has no levels in its list. The order of the Admin gives the same result where one site is better.

### A mean popularity of all sites

- They count other people, in another way, over another time. The number would mean nothing.

### A list `reading` beside `unreachable`

- The answer then says by itself why something is missing. But AEP-217 wants the reason in another method, and AEP-132 knows no such field. The state of the site has it.

### The jobs say when the catalogue is complete

- A log of the work in the background says what runs, and not if an answer is complete: work that has not begun, or that failed, does not run either.

### One call for the status of the whole server

- GetLibrary, ListSites and ListHealthIssues say it, and the first page of `/docs` names them. One call for all can come when clients still miss it.

## Consequences

- A pack that nobody offers is not in the catalogue.
- A wrong name on one site makes two entries of one pack. Two packs with one name on different sites become one. Each release still shows what its site says.
- Few packs have levels and a popularity, so a filter by level leaves out most. The page says so.
