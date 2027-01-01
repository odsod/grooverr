---
status: done
done: 2027-01-01
design:
  - ../adr/0037-one-catalogue.md
  - ../adr/0038-events.md
  - ../adr/0039-step-artists.md
  - ../prd/discovery.md
---

# Plan: One catalogue in Discover

## Goal

- Discover and the API show one catalogue over all sites, with levels, plays, events and step artists. An agent that has only the skill can use it.

## Scope

- **In:** publications, their songs and stats, events, step artists, the page, the guide for agents, and tries with the real sites.
- **Out:** a wanted list, automatic downloads, scores of events, profiles of players in Discover, and a copy of the spreadsheet in Grooverr.

## Steps

One pull request each, in this order.

1. **Packs of the catalogue** ([#89](https://github.com/odsod/grooverr/issues/89)): the worker that reads the sites, the full lists that stay, joining, `GetPublication` and `ListPublications`.
2. **Events and step artists** ([#90](https://github.com/odsod/grooverr/issues/90)): the spreadsheet, two short lists of corrections, and the links from packs, steps and rankings.
3. **Songs and stats** ([#91](https://github.com/odsod/grooverr/issues/91)): `PublicationSongService` and `GetPublicationStats`.
4. **Discover** ([#92](https://github.com/odsod/grooverr/issues/92)): the page and the guide. The lists for each site go away, with `copy_releases` and the releases of a ranking entry.
5. **The original pack of a song** ([#96](https://github.com/odsod/grooverr/issues/96)): `has_song()` and `in_publication()`, by the hashes of charts, so that songs in a folder of one's own also show what the catalogue knows.

After step 3 and after step 4, agents that know only the skill get 10 tasks, as in [ADR-0031](../adr/0031-documentation-for-agents.md#checks). After step 4, somebody walks through the page with real data.

## Open questions

- None.

## Done when

- `mise run build` passes for each step, and `mise run criteria` shows each criterion of the PRD as proven.
- **Real sites:** the catalogue is read once. A second start makes no request for the same lists. A list of the whole catalogue takes less than 200 ms (median of 20).
- **Agents:** 18 of 20 runs are right for each of three kinds of agents, none invents a pack, and the median of failed calls is at most 1.
- **Page:** each flow works on a computer and on a phone, in light and dark, and with the keyboard only.

## Progress log

Newest first.

- 2027-01-01: The plan is done. All five steps are released. The review of the whole page is in [#64](https://github.com/odsod/grooverr/issues/64).
- 2026-12-30: Step 5 is built and tried on the real site: 43,584 charts of 349 packs. A third round of the checks with agents, on the last version, has 18 of 18 right for each of
  the three kinds, with a median of 9 to 15 calls and of 0 failed calls.
- 2026-12-30: The checks with agents pass. Three kinds of agents each got an address, a key and the skill, and 10 tasks on a copy of a server with the real catalogue. Eight
  tasks ran twice and the two with a download once, so there are 18 runs for each kind. A script compared each answer with the API or with the library.

  | Kind   | Round 1, right | Round 2, right | Median of calls | Median of failed calls |
  | ------ | -------------: | -------------: | --------------: | ---------------------: |
  | Claude |       13 of 18 |       17 of 18 |              14 |                      0 |
  | agy    |       16 of 18 |       18 of 18 |              10 |                      0 |
  | pi     |       17 of 18 |       18 of 18 |              15 |                      0 |

  No agent invented a pack. Round 1 failed mostly for faults of the check itself: a key with a too low role, and right answers that the script did not accept. The miss in round 2
  searched the sites once for each pack, about 5,000 times, and did not finish. The guide and the comment of `ListReleases` now say not to do that.

- 2026-12-30: Added: `Publication.tags` and `Pack.tags` in step 2, and step 5.
- 2026-12-30: The first run on the real sites had 10,863 packs from 8 sites, and lists in under 50 ms. It showed that only the first page of ITGdb was read, and that the date of a site can be its last change.
- 2026-12-30: The plan is written, and the schema is reviewed.
