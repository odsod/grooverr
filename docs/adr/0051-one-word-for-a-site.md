---
status: accepted
date: 2027-01-01
---

# ADR-0051: "Site" is the one word for where packs and scores come from

## Context

- StepManiaOnline, ArrowCloud and the others have two names here. The API says "indexer", the page says "site", and the code, the documents and the comments of the schema mix
  them. So the schema has `SITE_DOWN` beside `INDEXER_BLOCKED`, for the same thing.
- There is exactly one indexer for each site ([ADR-0009](0009-sites.md)), so the two words never tell two things apart.
- "Indexer" is the word of Prowlarr and Sonarr, and comes from Usenet. The community of the game does not use it: the websites, the guides and the forks of the game say
  "site" or "website", and DeadSync says "site" and "score service".
- Some of them have no packs, only scores or events. Nobody would call those an indexer.

## Decision

**A site is a website that Grooverr can read: for packs, scores or facts. That is its only name, in the API, the code, the database, the documents and on the page.**

| Now                                         | Then                                   |
| ------------------------------------------- | -------------------------------------- |
| `Indexer`, `indexers/{id}`                  | `Site`, `sites/{id}`                   |
| `IndexerPlayer`, `indexers/{id}/players`    | `SitePlayer`, `sites/{id}/players`     |
| `IndexerPlay`                               | `SitePlay`                             |
| `IndexerService`, `RefreshIndexer` and more | `SiteService`, `RefreshSite` and more  |
| `indexer`, `indexers`, `indexer_players`    | `site`, `sites`, `site_players`        |
| `INDEXER_BLOCKED`, `INDEXER_CHANGED`        | `SITE_BLOCKED`, `SITE_CHANGED`         |
| `INDEXER_PLAYER_MISSING`, `INDEXER_REFRESH` | `SITE_PLAYER_MISSING`, `SITE_REFRESH`  |
| `site_url` of a site and of its player      | `page_url`, as a release has it        |
| The crate `grooverr-indexers`               | `grooverr-sites`, with one module each |
| The tables `indexer`, `indexer_player`, …   | `site`, `site_player`, …               |

- **The IDs stay,** such as `stepmania-online`. So do `SITE_DOWN`, the setting `GROOVERR_SITE_CACHE_HOURS`, and the addresses of the page.
- **Any other website is a "website",** such as one from which a person gets a file with a browser.
- **The old names are gone, and not kept beside the new ones.** A client that uses them gets an error.
- **An upgrade keeps what people chose and what was read:** which sites are on, their order, the chosen players and their plays, the links of players, the
  downloads and the activities. The paths in them change too. No site is asked again only because of the new name.
- **A machine keeps it so.** A check fails if "indexer" is in the schema, the code, the page, the guides or the documents. Only the research, the ADRs that
  compare Grooverr with the arr apps, this ADR, and the plans can have it. Plans are deleted when they are old.

## Alternatives considered

### Two words with two meanings

- An indexer would be what Grooverr keeps, with its state, and a site the website outside. It is a smaller change. But with one for each, the difference helps nobody, and
  no machine can check which one a sentence means. So the mix comes back.

### "Indexer" everywhere

- Who knows Sonarr knows it. But players do not, and the page is for them. "The page of the player on the indexer" is also not English.

### "Source", "service" or "provider"

- "Source" can also mean where one pack came from, and [ADR-0022](0022-api-schema.md) rejected it. DeadSync says "score service", but a list of packs is no such service.
  "Provider" is a word of programs.

## Consequences

- The API breaks once, for all who call it. That is cheap now, while the project is unstable, and not later.
- A reader who knows the arr apps must learn that our site is their indexer. The terms in [ADR-0002](0002-high-level-architecture.md) say it once.
- Accepted ADRs get the new word, but no other change. ADR-0009 gets a new title and file name.
