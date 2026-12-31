---
status: done
done: 2026-12-31
design:
  - ../adr/0043-movement-rating.md
  - ../adr/0016-code-structure.md
  - ../prd/library.md
---

# Plan: What a chart plays like

Issue: [#66](https://github.com/odsod/grooverr/issues/66)

## Goal

- A chart for one pad shows what it plays like beside its level, and charts and songs can be found by it.

## Scope

- **In:** the crate `movement-rating`, `Chart.Stats.movement_rating`, its filter and order, and the page.
- **Out:** doubles, charts that are hard to read, a rating before the download, and the spider chart ([#94](https://github.com/odsod/grooverr/issues/94)).

## Steps

1. **The design:** the PRD, ADR-0043, the line in ADR-0016, and the research. The maintainer accepts them before any code.
2. **The crate:** the formula, its tests, its license, and the check of the borders.
3. **The fit:** a program that measures a folder of packs, and a script that makes the weights and tests them on other packs.
4. **The server:** the schema, the landings from `rssp`, the filter, the order, and a new number of the reader.
5. **The page:** the details of a chart, a column that sorts, and a filter beside that for the level.
6. **The proof:** see below.

## Open questions

- None.

## Done when

- `mise run build` passes, with a test for AC-22, AC-23, AC-24 and AC-26 of the PRD.
- The same landings give the same rating as in the original JavaScript with our weights, to 0.001.
- AC-25 holds for ITL Online 2022 and 2025, and for Stamina RPG 4, 5 and 9, each on its own.
- For charts that the original rates 7 or more, the median difference is at most 0.3.
- `mise run validate` finds nothing new in a real library, and AC-6 still holds.
- A person has looked at charts that they know (skipped, see the log).

## Progress log

- 2026-12-31: The design is written, and the maintainer accepted it.
- 2026-12-31: Steps 1 to 5 are done. The first draft of the research counted 2,365 charts in the fit. They were about 1,600, and all its numbers are measured again with the final code.
- 2026-12-31: Arrows in a warp counted as steps, and a chart with many warps lost real ones. Both are corrected, and all is measured again.
- 2026-12-31: AC-25 does not hold above level 20, where 89.9% or less are within one level. The maintainer accepts that, so AC-25 is for charts up to level 20.
- 2026-12-31: `mise run validate` finds no differences in four complete packs. In the simfiles of a library of 18,101 songs, it finds the same as without this change, and the first read is well within AC-6.
- 2026-12-31: A difference of less than one level within one scale says little, and the page says so. The solver of the original is looked at again later.
- 2026-12-31: The maintainer skips the look at known charts by a person. A test with players is part of [#140](https://github.com/odsod/grooverr/issues/140).
