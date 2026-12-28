# ADR-0009: Sources and downloads

## Status

Proposed

## Date

2026-12-28

## Context

- Packs are spread over many sites. Some have an API, some only web pages, and
  some only a folder of zips.
- The sites offer different things: a catalogue, details, whole packs or single
  songs.
- Prowlarr has solved this for many more sites
  ([research](../research/prowlarr.md)).

## Decision

### One interface for all sources

- Each source has a name, settings, a test, a status, and a list of what it can
  do: `search`, `details`, `preview`, `pack` and `song`.
- All sources return the same kind of result, with an ID that is used to download
  it.
- A source is Rust code behind this interface.
- The first sources differ on purpose, so that they prove the interface:

| Source                                                | Proves                      |
| ----------------------------------------------------- | --------------------------- |
| [StepManiaOnline](../research/stepmaniaonline.md)     | A large catalogue           |
| [Etterna Online](../research/etterna-online.md)       | A JSON API, keyboard packs  |
| [Simfile Archive](../research/simfile-archive.md)     | Checksums and licenses      |
| [Zenius-I-vanisher](../research/zenius-i-vanisher.md) | Web pages, single songs     |
| Web folder                                            | Any URL that lists zips     |
| Link or upload                                        | Everything without a source |
| [ITGdb](../research/itgdb.md)                         | Details without downloads   |

### From search to library

- **Search, then grab**, as in [Sonarr](../research/sonarr.md). Every download
  starts with a request from a person or an agent.
- Grooverr downloads by itself. No download client is needed.
- A queue shows each download. An import that fails stays there with its reason,
  until a person or an agent fixes or removes it.
- An archive is untrusted: no path outside its folder, no symlinks, and a size
  limit. It is unpacked beside `packs/` and renamed into place when complete.

### Single songs stay in their pack

- A single song goes to `packs/<Pack>/<Song>/`, under the pack it was published
  in. The pack is marked as incomplete, and can be completed later.
- A category on Zenius-I-vanisher counts as a pack.
- A user's own collection there, such as "<name>'s Simfiles", counts as one too.
- A song with no known pack goes to `packs/Singles/`, whatever its source. The same
  loose song can be on several sites, so one pack per site would split and repeat
  them. The database records the source.

### Access and load

As in Prowlarr:

- Wait at least 2 s between requests to a site. Pause a source that fails, for
  longer each time. Obey `Retry-After`.
- Optional limits per source for searches and downloads.
- A user can store a browser cookie for a site that needs a login. The API never
  returns it.
- `robots.txt` is not checked. A user asks for each download, and the rules above
  limit the load.

## Alternatives considered

### Use Prowlarr as the source

- Its results are torrents and Usenet posts. Simfile sites offer plain zips.

### Definitions in YAML, as in Prowlarr

- Worth it for hundreds of similar sites. We have few, and they differ a lot.

### One group for all single songs, as in DeadSync

- It loses the pack that the song was published in, and the pack cannot be
  completed later.

### A wanted list, as in Sonarr

- Sonarr waits for episodes that do not exist yet. A pack is either in a source,
  and can be downloaded now, or it is not.

## Consequences

- A new site needs a new release of grooverr. A web folder or a link works
  without one.
- A web page can change and break a source. Its status shows that.
- The game can show a pack with only one song.
