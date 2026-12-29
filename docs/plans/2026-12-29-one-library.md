# Plan: One library that keeps its originals

- Status: In progress
- Design: [ADR-0004](../adr/0004-original-files.md), [ADR-0010](../adr/0010-sync-correction.md),
  [ADR-0025](../adr/0025-refreshing-folders.md), [library](../prd/library.md)

## Goal

- The game and Grooverr read the same packs. A user corrects them, and can always go back to the original.

## Scope

- **In:** no projections any more, `Library` becomes `Folder`, corrections in the files, restore.
- **Out:** the web page, hiding songs, and a check of the sync from the music.

## Steps

One commit each, in this order.

1. The documents.
2. Projections go.
3. `Library` becomes `Folder`, and "catalog" becomes "library".
4. Correct and restore.
5. A review for simplicity, and `mise run validate` with a real library.

## Open questions

- A person must see one corrected pack in the game (level 4 of [ADR-0029](../adr/0029-validation.md)).
