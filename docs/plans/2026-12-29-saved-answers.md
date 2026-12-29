# Plan: Saved answers of the sites

- Status: Done 2026-12-29
- Design: [ADR-0009](../adr/0009-indexers.md#saved-answers), [ADR-0018](../adr/0018-deployment.md#settings),
  [ADR-0021](../adr/0021-database-model.md), [ADR-0030](../adr/0030-rankings.md), [discovery](../prd/discovery.md)

## Goal

- Discover is there at once, also after a new start of the server, and a site that is down does not empty it.

## Scope

- **In:** releases and rankings in the database, one time for all, a way to ask now, the age of an answer, `has_releases`.
- **Out:** the web page, asking a site before somebody looks, and archives and previews, which have their own cache.

## Schema

| Change                                 | Is                                                                                               |
| -------------------------------------- | ------------------------------------------------------------------------------------------------ |
| `Indexer.has_releases`                 | Output only. ListReleases and CreateDownload work for it                                         |
| `Release.read_time`                    | Output only. When Grooverr read it on the site                                                   |
| `Ranking.read_time`                    | The same. `update_time` stays: when the site changed it                                          |
| `RefreshIndexer(path)` gives `Indexer` | For a Member, as RefreshLibrary. Idempotent. It answers at once, and the next list asks the site |

- "Look again" on the page: RefreshIndexer for each site that is on, and then the same lists again.

## Database

- One new table, `site_answer`: `indexer`, `query`, `read_time`, `answer` (JSON). The key is `indexer` and `query`, so a new answer replaces the old one.
- `query` is `newest`, `search:<words>`, `pack:<id>`, `release:<id>`, `all-packs` or `rankings`.
- One new column, `indexer.refresh_time`. An answer is good if its `read_time` is after `refresh_time`, and not older than the setting.

## Steps

The tests come with the code, and use only made-up sites.

1. **`has_releases`** in the schema and the answer.
2. **One module for saved answers,** `indexer/answer.rs`: read, save, and "ask, or take the old one". Releases and rankings both use it, and the two caches in memory go
   away. So do `rankings_kept` (`has_rankings` takes its place) and the fixed times. The setting comes with it.
   - Two calls at the same time with the same question ask the site once. Rankings have a lock for that today, and releases have none.
3. **`read_time`,** and the old answer if a site is down, in the lists and in GetRelease, GetRanking and the entries.
4. **RefreshIndexer.**
5. A review for simplicity.

## Open questions

- None.

## Done when

- `mise run build` passes, with a test for each of these:
  - A new start of the server on the same database asks no site for a list that it had (AC-9).
  - After the time of the setting, the site is asked again. A value that cannot be stops the start with a clear message.
  - A site that is down gives its old answer with `read_time`, and is in `unreachable` (AC-10). Without an old answer, it is only in `unreachable`.
  - A release that the site has no more is `NOT_FOUND`, also with an old answer.
  - RefreshIndexer asks nothing. The next list asks once, and the one after it does not.
  - After RefreshIndexer with the site down, the old answer is still there.
  - An answer that cannot be read counts as not there.
- A real run: Discover, a new start of the server, and Discover again with no request to a site.

## Progress log

Newest first.

- 2026-12-29: Tried with the real sites: the first lists took 2 to 3 s each. After a new start they took 0.05 s or less, with no way to reach a site. After
  RefreshIndexer, still with no way to reach one, the same lists came, and the sites were named.
- 2026-12-29: All steps are built.
- 2026-12-29: The plan is written.
