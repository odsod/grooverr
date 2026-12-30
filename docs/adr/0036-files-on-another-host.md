---
status: proposed
date: 2026-12-29
---

# ADR-0036: Files on another host

## Context

- [ADR-0009](0009-indexers.md) has indexers whose files are on the site itself. On [Etterna Online](../research/etterna-online.md) they are on another
  host. [ITGdb](../research/itgdb.md) has no files, but a link for most packs: to StepManiaOnline, Google Drive, Dropbox and others.
- People paste the same kinds of links.
- Google Drive and Dropbox send a file without a login, and also parts of it.

## Decision

### A link becomes the address of a file in one place

| Link                           | The file is                                       |
| ------------------------------ | ------------------------------------------------- |
| A pack page of StepManiaOnline | Its download on that site                         |
| A file on Google Drive         | Its direct download                               |
| Dropbox                        | The same link, that asks for the file and no page |
| A folder on Google Drive, Mega | Not supported                                     |
| Any other                      | What it gives                                     |

- **Indexers and pasted links use the same rules.**
- **ITGdb is an indexer with releases,** and not only a source of details as ADR-0009 planned.
- **The link is read when a person gets the pack,** and is no field of a release.

### A song comes out of the file of its pack, wherever that is

- What ADR-0009 says for StepManiaOnline holds for each site that has the songs of a pack and a link to one file. The host must send parts of a file. If it does
  not, the answer is `NOT_IN_ARCHIVE`: get the whole pack.
- A site that has an archive for each song, such as Zenius-I-vanisher, still uses that.

### A file that fails says nothing about the indexer

- A file that cannot be got fails the download or the preview. The state of the indexer stays, because its lists still work. This is so on all sites.
- **`LINK_UNSUPPORTED` is a new reason:** there is no link, its host is not supported, the host refuses, or it sends a web page and no file. The message names the
  host, and says to get the file in a browser and upload it.
- A host that is down is `SITE_DOWN`, as before. Another try can work.

### Load and cookies

- **The limit of requests is for each host,** and not for each indexer. A pack of ITGdb that is on StepManiaOnline counts there.
- **No cookie goes with a request for a file.** No site with releases needs one.

### Rankings do not ask ITGdb for all its packs

- It shows its list in dozens of pages. That is not "a few requests" ([ADR-0030](0030-rankings.md#consequences)), and somebody would wait for it.
- So an entry of a ranking does not name a release of ITGdb. A search finds it.

## Alternatives considered

### The link as a field of the release

- Saves one request. But a link can change or end, and a client could use it past the limits.

### ITGdb only for details of packs from other indexers

- It needs a match by name and a new kind of indexer. With links, ITGdb is like all others.

### Read the pages of Mega, MediaFire and others

- They need scripts or keys in a browser, and change often. Few packs use them ([research](../research/itgdb.md)).

### Unpack `.rar`

- Few packs have it, and no part of it can be read alone. The download fails with a clear reason.

## Consequences

- A new site whose files are elsewhere needs only its lists.
- No link, or a host that is not supported, is known from the page of the pack: its songs have no preview. A dead link or another kind of file is seen only
  when somebody gets it.
- Google Drive and Dropbox can change their addresses. Then one place changes.
