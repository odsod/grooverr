---
status: accepted
date: 2026-12-28
---

# ADR-0009: Indexers and downloads

## Context

- Packs are spread over many sites. Some have an API, some only web pages, and
  some only a folder of zips.
- The sites offer different things: a list of packs, details, whole packs or single
  songs.
- Prowlarr has solved this for many more sites
  ([research](../research/prowlarr.md)).

## Decision

### One interface for all indexers

- **Grooverr has one indexer for each site that it knows.** Nobody adds or deletes one. An Admin turns it on
  or off.
- **An Admin says which site comes first,** with a `priority` from 1 to 50, as in Sonarr. If several have the same pack, a download gets it
  from the first one that has a file, also if another one has more songs. One rule for all is simple to reason about, and a person can choose another site for one download.
- Each has a test, and a state: it works, it waits after a failure, or its site has changed.
- **A site that only says what is good is an indexer too,** without releases: see [ADR-0042](0042-numbers-of-sites.md).
- **An indexer says once what it gives** (`provides`): releases, levels, plays, charts, tags, events, step artists or players. The server asks by that, and names no site.
- Each result says if it is a pack or a song, and if it has a preview.
- All indexers return the same kind of result, with an ID that is used to download
  it.
- **An indexer is one Rust module behind one trait.** What a site does not give, its module leaves out. The modules are private, so nothing else can depend on a single site.
  A new site is one file, with its tests, and one line in the list of all indexers.
- The sites with packs are [StepManiaOnline](../research/stepmaniaonline.md), [Etterna Online](../research/etterna-online.md),
  [ITGdb](../research/itgdb.md), the [reenigne mirror](../research/reenigne-mirror.md) and [Simfile Archive](../research/simfile-archive.md). A link or an upload brings
  everything else.
- **A few packs on a page without a list for programs are a table in the module,** with the official name, the number of songs, the size and the link of each. So it is with
  [ddrpad.com](../research/ddrpad.md). It asks nothing of the page, and a file that is gone fails its download. It has only packs where its copy is
  better than that of the other sites, because the order of the sites is for all packs.
- **A site that does not want programs has no indexer.** So [Zenius-I-vanisher](../research/zenius-i-vanisher.md) has none: its `robots.txt` allows only Googlebot,
  and it blocks programs. What a person gets there in a browser can be uploaded.

### From search to library

- **Search, then grab**, as in [Sonarr](../research/sonarr.md). Every download
  starts with a request from a person or an agent.
- Grooverr downloads by itself. No download client is needed.
- **The same pack in several indexers is one result,** with the others in it. An indexer that fails is named, and
  the others still answer.
- Each result says if the library has it. A match is the name and the number of songs. A song is matched by the name of its pack and its title.
- A queue shows each download. An import that fails stays there with its reason,
  until a person or an agent fixes or removes it.
- An archive is untrusted: no path outside its folder, no symlinks, and a size
  limit. It is unpacked in a hidden folder beside the packs, `._grooverr`, that no scan reads. So it is on the same disk, and is
  renamed into place when complete.

### From a pack to one of its songs

A pack is large, and a person wants to choose first. Each step costs the site a little more, so each is a call of its own:

| Step                    | Call                                      | StepManiaOnline                        |
| ----------------------- | ----------------------------------------- | -------------------------------------- |
| See the songs of a pack | ListReleases with `pack_release == "..."` | The page of the pack                   |
| See all of one song     | GetRelease                                | The page of the song, with its levels  |
| Hear it, see its steps  | GetReleasePreview                         | Its files from the archive of the pack |
| Get it                  | CreateDownload                            | Its files from the archive of the pack |

- **The songs come from a page, and not from the archive.** The site counts each read of an archive as a download, and an archive has no levels without
  its simfiles.
- **No site has an archive of one song.** But StepManiaOnline sends parts of an archive. Grooverr reads the list of files at its end, and then only the
  folder of the song.
  - Out of these parts it makes an archive of that song. So a preview and a download are the same for each site.
  - The title in the simfile decides, because the site has its titles from there. The name of the folder only says where to look first, without marks
    and without what is in brackets.
  - Then come the folders with another name, those that share the most words with the title first, such as `[Food Week] - First Song`,
    `179428first_song` or `dp-firstcut`. A folder that has the name of another song of the pack comes last.
  - Of these, Grooverr reads only the simfile, because it is small. It looks into at most 20, because a site gets only a few requests at once.
  - If none or several fit, the download fails with `NOT_IN_ARCHIVE`, and says to get the whole pack.
  - `HEAD` is never sent, and two reads of one pack wait for each other.
- **A preview fetches ahead for the download.** What it got goes into the cache of previews ([ADR-0014](0014-chart-preview.md)), and the download of the song takes it from there.
- **A song that the library has is previewed from the library.** `song` in the release says so, and no site is asked.
- **A site says what it knows.** A list can have only the lowest and the highest level, and GetRelease each one. What a site does not say is not set.

### Single songs stay in their pack

- A single song goes to `packs/<Pack>/<Song>/`, under the pack it was published
  in. The pack is marked as incomplete, and can be completed later from [its release](0037-one-catalogue.md#the-release-of-a-pack).
- A song with no known pack goes to `packs/Singles/`, wherever it came from. The same
  loose song can be on several sites, so one pack per site would split and repeat
  them. The database has the page that each came from.
- How the songs are found in an archive: see [ADR-0040](0040-archives.md#one-rule-for-the-layout).

### Access and load

As in Prowlarr:

- A site gets at most 5 requests at once, and then one every 2 s (a token bucket). So a click is fast, and an agent
  that asks for a hundred things is slowed down. The limit is for the whole server, because a site sees only one
  Grooverr.
- Pause an indexer that fails, for longer each time. Obey `Retry-After`.
- The same question asks a site again only after a day: see [Saved answers](#saved-answers).
- **People go first.** A reading in the background makes no request while a person waits for the same site.
- An indexer whose site changed stays off until the server starts again, because a new version may read the site.
- **A site that refuses with status 401 or 403 blocks programs.** It is asked again by itself after 20 to 28 hours. The time is random, so that not all servers
  come back at once. To ask more often can make a block last longer. Grooverr does not act as if it was a browser to get in.
- **There is no login and no cookie.** No site that we read needs one.
- **We read the `robots.txt` of a site before we add it.** The program does not check it. A user asks for each download, and the rules above limit the load.

### Saved answers

- **What a site answers is saved in the database:** the newest, a search, the songs of a pack, the details of a release, and the full list
  ([ADR-0042](0042-numbers-of-sites.md#a-site-gives-all-that-it-knows-in-one-list)). So a new start of the server asks no site again, and the next page of a search asks none.
- **An answer is good for 24 hours.** `GROOVERR_SITE_CACHE_HOURS` changes that ([ADR-0018](0018-deployment.md#settings)). It is one time for all sites and all
  questions, because a person cannot know what is right for each.
- **RefreshIndexer is the way to ask now.** From then on, all saved answers of that site are old, and the next list asks the site. It asks nothing by
  itself, so it costs the site only what somebody looks at. The limit of requests and the pause after a failure stay.
- **An old answer is better than none.** If the site cannot be asked, the old answer is the result, and `unreachable` still names the site.
- **`read_time` says how old it is,** in each release: when Grooverr read it on the site.
- An answer is deleted 30 days after it was read. The full lists and the songs of a pack stay: see [ADR-0037](0037-one-catalogue.md#no-database-stands-behind-it).
- If the site says that a release is gone, the old answer is not used.

## Alternatives considered

### A time for each site, or for each kind of question

- New packs and random lists change more often than an old pack. But then nobody can say how old a page is without knowing the rules. One time, and a
  way to ask now, are enough.

### A field in the requests of the lists, to ask now

- Three methods would have it, and the next page must not send it. And a client that always sends it turns the saved answers off.

### Delete the saved answers to ask now

- If the site is down at that moment, there is nothing left to show.

### Indexers that a user adds, as in Prowlarr

- Needed when a user can have two of one kind, or gives an address. Our sites are fixed, so a list to turn on
  is simpler. A kind with an address, such as a web folder of zips, can bring Create and Delete later.

### Limits for each indexer, for each day

- Prowlarr has them. Grooverr limits its requests, and a person asks for each download.

### One crate for each site

- The compiler then guards the borders. But that is one more package for each site, and one for what they share, and nobody uses a site by itself. Private modules give
  nearly the same.

### A solver of the checks of Cloudflare, as in Prowlarr

- Another program with a whole browser, only to get past a check that the owner of a site turned on. The saved lists are enough until the block ends.

### Use Prowlarr

- Its results are torrents and Usenet posts. Simfile sites offer plain zips.

### Definitions in YAML, as in Prowlarr

- Worth it for hundreds of similar sites. We have few, and they differ a lot.

### One group for all single songs, as in DeadSync

- It loses the pack that the song was published in, and the pack cannot be
  completed later.

### A wanted list, as in Sonarr

- Sonarr waits for episodes that do not exist yet. A pack is either in an indexer,
  and can be downloaded now, or it is not.

## Consequences

- A new site needs a new release of Grooverr. A link or an upload works
  without one.
- A web page can change and break an indexer. Its status shows that.
- The game can show a pack with only one song.
