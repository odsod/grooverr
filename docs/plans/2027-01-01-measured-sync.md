---
status: done
done: 2027-01-01
design:
  - ../adr/0051-measured-sync.md
  - ../prd/library.md
---

# Plan: Show, measure and correct the sync

Issues: [#46](https://github.com/odsod/grooverr/issues/46), and the sync part of [#48](https://github.com/odsod/grooverr/issues/48)

## Goal

- A person sees the sync of each song, and can bring a pack to NULL sync in one step.

## Scope

- The server, the API and the page. The exact preview ([#47](https://github.com/odsod/grooverr/issues/47)) is not in it.

## Steps

1. **Design:** research, ADR, PRD and schema.
2. **Accept:** when ADR-0051 is accepted, ADR-0010 becomes superseded and its links move. The parts of ADR-0004, ADR-0014, ADR-0022 and ADR-0050 that it
   changes are corrected: the rule that a simfile is corrected once, the true sync of a preview, the methods of Library, the job types, and what `STOPPED` means.
3. **Test the method** on real songs with a known sync. Nothing that measures is built before this.
4. **Correct:** UpdateSong, BatchUpdateSongs and the `sync` of UpdatePack, and the record beside the original. CorrectSongSync, CorrectPackSync and their batches go.
5. **Measure:** the worker, the table, the job and the switch.
6. **Page:** the sync on songs and packs, the filter, the review of a pack, and the switch.
7. **Guide:** "Correct packs and songs".

## Open questions

- Is the spread of songs with MP3 in the songs, or in the measurement? [#199](https://github.com/odsod/grooverr/issues/199) finds out. Until then, such a song is uncertain and not out of sync.
- Does DeadSync play the music files that its decoder refuses here?

## Done when

- `mise run build` passes, and `mise run criteria` shows AC-2, AC-7 and AC-45 to AC-57 of the library as proven.

## Progress log

Newest first.

- 2027-01-01: The judge of `mise run validate` applied the label of `Pack.ini`, which DeadSync does not do by default. Corrected: no differences.
- 2027-01-01: Steps 4 to 7 are done. "Restore originals" of a pack asks first, because the name and the series that a person gave it go back too.
- 2027-01-01: Step 3 is done: songs that say ITG measure 9.1 ms, and songs that say NULL 0.0 ms ([research](../research/9ms-sync.md#real-songs)). So "Fix sync" takes the measured value, and measuring is on by default.
- 2027-01-01: Step 2 is done: the maintainer accepted ADR-0051 and the schema.
- 2027-01-01: The mockups changed the schema: a measurement has a state, and `Song.sync` goes. To fix a pack stays two calls.
- 2027-01-01: The maintainer agreed to plain words on the page, after a second round of mockups. The technical words are in "Details" and "Advanced".
- 2027-01-01: The maintainer agreed, with mockups: a warning if only one song is corrected, and the songs that stay as they are have their names in the dialog.
- 2027-01-01: The maintainer chose the simpler model: the offset of a song and the label of a pack are fields, and there are no calls for a kind of correction.
- 2027-01-01: The ADR, the PRD and the schema are written, for a review.
- 2027-01-01: The maintainer chose: measured corrections as in DeadSync, a job for the progress, and a switch to opt out.
