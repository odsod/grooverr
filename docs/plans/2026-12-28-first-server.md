# Plan: First server

- Status: Active
- Design: [ADR-0016](../adr/0016-code-structure.md), [ADR-0027](../adr/0027-from-call-to-answer.md),
  [ADR-0028](../adr/0028-background-work.md), [ADR-0029](../adr/0029-validation.md)

## Goal

- The server has all methods of the schema, and is checked against a real library.

## Scope

- **In:** the server, its tests, the commands, the container image.
- **Out:** the web page, a release, and calls to real indexer sites.
- **Methods that are not built yet** answer with the error `UNIMPLEMENTED` of Connect, and are in the report.
- All work is on one branch with one draft pull request. Nobody pushes to `main`.

## Order

**One agent builds the foundation and the models. The others start when it has passed its gate,** because they copy its patterns.

| Phase          | Parts                                                                                                                                                      | Agents            |
| -------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------- |
| 1. Foundation  | Workspace, generated code, lints, commands. All tables. The step before all methods, errors, pages, filters, workers, test server, judge. User and Session | 1                 |
| 2. Models      | Library with its refresh, Series, Pack, Song, Chart. Player, Playlist. `mise run validate`                                                                 | 1                 |
| 3. In parallel | **A:** previews, media, corrections and deletes, health. **B:** favorites, scores, player stats. **C:** user access, API keys, activity                    | 3                 |
| 4. In parallel | **D:** projections, sync, stats. **E:** downloads from links and uploads. **F:** courses, only read                                                        | 3                 |
| 5. If time     | Indexers against fake sites, writing of courses, container image, saved old databases                                                                      | Up to 3           |
| 6. Whole       | `mise run validate` with a complete library, the list of criteria, a last review                                                                           | 1, and a reviewer |

### Gates

A phase starts only when the one before has passed:

- `mise run build` passes, inside the limits of ADR-0017.
- `mise run validate` has no difference without a reason (from phase 2).
- A new reviewer, who did not write the code, has compared it with the ADRs, and no finding is open.
- The ADRs say what the code does.

**The gate after phase 2 is the strictest,** because all later code copies what is there.

## When the design is wrong or silent

We expect this. **The design is corrected, and never worked around in the code.**

### Find it early

- Before an agent writes a part, it reads the PRD, the ADRs and the schema of that part, and lists what is missing, what
  contradicts, and what it assumes. The orchestrator answers all of it first.
- Phase 2 has the riskiest assumptions on purpose: a large filter, slow work, and files of the game. They fail before other
  code depends on them.

### Who decides

| What                                                                                     | What happens                                                                                |
| ---------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------- |
| An ADR answers it                                                                        | Follow it                                                                                   |
| Nothing answers it, and it is only inside one module                                     | The agent takes the simplest way that fits the [principles](../adr/0013-api.md#principles)  |
| It touches the schema, `server/`, a file format or several modules, or an ADR is wrong   | The agent stops that part and tells the orchestrator what it saw, with a test or an example |
| It changes what a PRD promises, can lose data of a user, or turns around a main decision | Nobody decides at night. The part is left out, and is a question for the maintainer         |

- **Only the orchestrator changes the schema and the ADRs,** and after phase 2 also `server/`. Only it merges into the branch.
- **A correction is one commit:** the schema, the ADR, the code, the test and all modules that have the same pattern. It can be
  reviewed and taken back alone.
- The schema can still change freely, because nobody uses it yet. All its lint rules stay on.
- **While a question is open,** the agent goes on with a part that does not depend on it.
- **If the same kind of problem comes a third time,** the pattern is wrong. The parallel work stops until it is corrected.

### Decisions to review

One line for each: what we assumed, what was true, what was chosen and why, and the commit. Those that are hardest to take back
come first.

- **Filters use the parser of `cel` and one table of ours**, not `cel2sql`: it cannot have functions of our own (ADR-0011).
- **`me` and `current` are replaced before all methods**, so no method knows them (ADR-0027).
- **A refresh always compares all libraries.** Without changes it takes less than a second, so no list of changes is needed (ADR-0025).
- **All text, paths and enums of filters have `in`.** Before, it was different for each list (comments of the schema).
- **Statistics of charts and `problems` are JSON in the database** (ADR-0026).
- **Three more crates of DeadSync,** for profiles and the length of the music (ADR-0007), and `rustix` (ADR-0011).
- **A chart without steps makes no copies** (ADR-0020).
- **A heart that the player takes back in the game stays away,** if it is the only difference in the file (ADR-0005). Before, it came back
  after each write of the game.
- **An explicit delete takes the song out of all projections first,** so the rule that protects the last copy needs no exception (ADR-0004).
- **Unfinished downloads are in the library,** in `._grooverr`, because a move to another disk is not complete or not at all (ADR-0024).
- **A preview plays in the true sync,** and not in the one of a projection (ADR-0014).
- **The 9 ms of a corrected offset are exact to 1 ms,** because we use the function of DeadSync, which rounds (catalog AC-7).
- **`UpdateUserAccess` refuses `players/me`,** because it would link the Admin who calls (schema).
- **A library that is not there makes its projections `FAILED` too** after 5 minutes. No song leaves, but a person sees one cause several
  times (ADR-0025).
- **An offset that lacks its `;` is corrected in the projection.** DeadSync plays such a song, but its own correction refuses it.
- **What cannot be read is not gone.** Songs, hearts, scores and playlists stay in the index while a disk or a file cannot be read, and
  the problem shows. Without it, a disk with faults took songs out of a projection (ADR-0004).
- **One file that cannot be read holds all removals from projections,** also a score of one player or a course with a mistake, because
  a filter can ask for what is in it. Songs still come, and a health issue names the file (ADR-0025).
- **A delete finds its folders with the scan of the refresh.** A pack that DeadSync does not take cannot be deleted through the API.
- **Courses have no comments.** DeadSync plays a line behind `//`, so grooverr shows it. `gain_seconds` is a whole number, as in the
  game.
- **Only StepManiaOnline is an indexer.** Nobody has seen the pages of Zenius -I- vanisher yet, so a parser would be a guess.
- **Migrations need fewer tools.** `schema.sql`, `db:migration`, `db:release` and the check for frozen files are gone from ADR-0026. Saved
  databases start with the first release, because until then migration 1 is edited freely.
- **A note of a preview can be before the music, and `fake` is a field and not a type.** The game plays 22 songs of the test library that
  way, and any type of note can be only to look at.
- **`SITE_DOWN` replaces `INDEXER_DOWN`,** also for links (schema).
- **The name of a course is not set if its file cannot be read,** as for a song (schema).

## When something does not work

- Two rounds of corrections for a part. After that it is left out, with the reason in the report.
- No test is removed or made weaker to pass a gate, and no lint rule is turned off for it.
- If a gate does not pass, the next phase does not start. A small server that works is better than a large one that does not.

## Open questions

Not built, and a PRD promises it:

- The space that copies would take, before a projection is made on another disk ([existing library](../prd/existing-library.md)).
- A hint when the folder of a library is one level too deep or too high (the same PRD).
- Previews of songs from an indexer, and the indexer Zenius -I- vanisher ([discovery](../prd/discovery.md)).
- The web page, as agreed.

## Done when

- All gates have passed, and the report has: the list of criteria, the numbers, the known differences, the decisions to
  review, and what a person must still check in the game.

## Progress log

Newest first.

- 2026-12-29: Phase 6: two reviews of the whole and the complete comparison with DeadSync, without differences. Indexers are built too.
- 2026-12-29: Phase 4 has passed: projections, downloads, courses. Of phase 5: writing of courses, the container image with CI, and `restore`.
- 2026-12-29: Phase 3 has passed: previews, corrections, deletes, health, favorites, scores, access and activity.
- 2026-12-29: Phase 2 has passed: the catalog, players and playlists. No difference with DeadSync for 20,000 songs.
- 2026-12-29: Phase 1 has passed: the base, users, keys and sessions.
- 2026-12-29: Phase 1 started.
- 2026-12-28: Draft.
