# Plan: Discovery, previews and rankings

- Status: Done 2026-12-29
- Design: [ADR-0009](../adr/0009-indexers.md), [ADR-0014](../adr/0014-chart-preview.md), [ADR-0030](../adr/0030-rankings.md),
  [discovery](../prd/discovery.md), [preview](../prd/preview.md)

## Goal

- Through the API alone, a client goes from a ranking to a release, its songs, a preview, a download, the catalog and a projection.

## Scope

- **In:** StepManiaOnline, Zenius-I-vanisher, ArrowCloud, itgcontent.net and ITL Online 2025.
- **Out:** the web page, other indexers, and sites that need a login.
- Tests never call the real sites.

## Steps

One commit each, in this order.

1. The documents and the schema.
2. Songs of a pack and of a search: their details, and links to the catalog. The same pack of several sites is one result.
3. The archive of one song, the cache of previews, GetReleasePreview, and a download from the cache.
4. A review of 2 and 3, for simplicity.
5. Rankings, with ArrowCloud.
6. Rankings of itgcontent.net and ITL Online 2025.
7. A review of 5 and 6.
8. One test of the whole way, against fake sites.

## Open questions

- None.

## Done when

- `mise run build` passes, and a test proves discovery AC-5, AC-7 and AC-8, and preview AC-4 and AC-5.
- No method answers that it is not built yet, and no finding of the reviews is open.

## Progress log

- 2026-12-29: The title in the simfile now decides which folder is the song. The two songs below have a preview.
- 2026-12-29: Done. The two reviews had 8 findings: 7 are taken, and 1 was not true for the site.
- 2026-12-29: By hand on the real sites: a chart of ITL led to a preview, a download and the same chart in the catalog.
- 2026-12-29: A token bucket replaces the wait between requests ([ADR-0009](../adr/0009-indexers.md)).
- 2026-12-29: A song whose folder has another name than its title has no preview. That was 2 of 20 songs in one pack, with a Japanese title and
  an English folder. The whole pack still works.
- 2026-12-29: The random packs of itgcontent.net come with their songs, in one answer.
- 2026-12-29: Active.
