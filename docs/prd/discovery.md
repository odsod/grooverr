# PRD: Discovery

- Status: Draft
- Updated: 2026-12-29
- Design: [ADR-0009](../adr/0009-indexers.md),
  [ADR-0030](../adr/0030-rankings.md),
  [ADR-0033](../adr/0033-places-and-patterns.md),
  [ADR-0004](../adr/0004-packs-and-projections.md)

## Problem

- Packs are spread over many sites, and each site works in its own way.
- A player wants to know if they already have a pack before they download it.
- Getting a pack into the game by hand takes many steps.

## Behavior

- Open Discover without a search → popular packs, new packs and events that the library lacks. Each list says which site it comes from.
- Search → results from all enabled indexers in one list. Each result shows its
  indexer, size, number of songs if known, and whether the catalog has it.
- The same pack in several indexers → one result that names each of them. A download uses the first in the order that an Admin
  chose, and the person can choose another.
- Download needs the Editor role. Another user sees who can do it.
- Get a pack → it shows in the queue with its progress, and then in the catalog.
- Get one song, where the indexer offers it → only that song is downloaded. Its
  pack shows as incomplete, and can be completed later.
- Paste a link or upload an archive → it goes through the same queue.
- A new pack comes into the game by itself only if the filter of the game asks for it, such as "all but
  hidden". Otherwise the player can put its songs on a list when they get it.
- Open a pack in the results → its songs with their levels show, where the indexer offers them. Each can be
  played as a preview, or downloaded by itself.
- A download is done → a link goes to its pack, or to its song. It can go on a playlist at once.
- Indexers page → turn indexers on and off, test them, and see their status.

### When something fails

- An indexer is down → the other results still show, and the indexer is named with
  the reason.
- A site needs a login → the indexer says so, and asks for a cookie.
- A song cannot be found in the archive of its pack → the queue says so, and to get the whole pack.
- A download stops → the queue shows the reason and a way to try again.
- An archive has no songs, or is not safe to open → it stays in the queue with the
  reason, and nothing is added to the catalog.
- The server restarts during a download → the item is still in the queue.

## Acceptance criteria

1. **AC-1** With one indexer down, a search returns the results of all others.
   _Check: system test._
2. **AC-2** No pack or song is downloaded without a request from a person or an
   agent. _Check: system test._
3. **AC-3** A download that is stopped at any point leaves no partial song in the
   catalog. _Check: system test._
4. **AC-4** An archive with a path outside its folder, or a symlink, adds nothing
   to the catalog. _Check: system test._
5. **AC-5** Getting one song and then its pack gives the same files as getting the
   pack at once. _Check: system test._
6. **AC-6** A saved cookie is in no API answer and no log. _Check: system test._
7. **AC-7** To list the songs of a pack reads no archive of the site. _Check: system test._
8. **AC-8** To download a song after its preview fetches no file twice. _Check: system test._

## Boundaries

### Covered by other PRDs

- Choose which songs the game shows → the [catalog](catalog.md) PRD.
- Hear and see a song before the download → the [preview](preview.md) PRD.

### Not planned

- A wanted list, or automatic download of new packs
  ([ADR-0009](../adr/0009-indexers.md)).
- Upload packs to a site.
- Approval of downloads. Only trusted users get the right to download.
