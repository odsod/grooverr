---
status: accepted
date: 2026-12-28
---

# ADR-0029: Validation with real libraries

## Context

- Tests with songs that we made check what we thought of. Real libraries have what nobody thinks of: wrong tags, odd names,
  several simfiles in a folder.
- Agents write the code and the tests. If both have the same wrong idea, the tests pass.
- DeadSync is the program that players use. What it shows is right, by definition.

## Decision

**DeadSync decides what is right, and a real library shows where we are wrong.**

### Four levels

| Level           | Command                      | Checks                                                                | When                    |
| --------------- | ---------------------------- | --------------------------------------------------------------------- | ----------------------- |
| 1. Rules        | `mise run test`              | One function                                                          | During work             |
| 2. API          | `mise run test`              | A complete server with test songs ([ADR-0017](0017-feedback-loop.md)) | During work, each push  |
| 3. Real library | `mise run validate <folder>` | A complete server with a folder of the user, compared with DeadSync   | Before a merge, release |
| 4. In the game  | By a person                  | Corrected packs show, play in sync, and lists and hearts go both ways | Before a release        |

### The judge

- **A small program that loads a folder as the game does,** with DeadSync's own loading code, and writes down all packs, songs,
  charts and hashes. It is the crate `deadsync-judge`, only for tests.
- **It uses nothing of ours,** not even `grooverr-deadsync`. We use the same parser as DeadSync, but in our own way, and that is
  where our mistakes are. A mistake in the parser itself is not ours: the game has it too.
- It also reads the playlists and favorites that we write.

### What `validate` does

1. Notes the name, size, time and content hash of each file.
2. Starts Grooverr with this folder, which it can only read, and with new folders for all else.
3. Compares all songs and charts of the API with the judge, and each note of each preview.
4. Copies some packs with their simfiles into a temporary folder, and starts Grooverr with it. It corrects the name, series, year and sync of
   each one, and stops the server hard in the middle. After the rest is done, the judge must find the new values, the same chart hashes, and each
   offset 9 ms lower.
5. Deletes the database. The new one must say the same. Then it restores all packs, and each file must be byte-identical to before.
6. Notes the times, the memory and the size on disk. It fails if a time is above the target of a PRD.
7. Checks that no file of the folder has changed.

It ends with a short report: what differs, with the file, and the numbers. **Each difference is a bug, or a line with a reason
in the list of known ones.**

- **A difference becomes a test song.** We make a small song with the same fault, for level 2. So the next agent needs no real
  library to find it.
- **It never gets the only copy of a library.** The guide says to use a copy or a snapshot, although `validate` only reads.
- The report has names of songs and folders of a person, so it stays outside the repo.

### Tests that read the schema

They hold for each method, also for one that is added later:

- A caller without a login, with a role that is too low, or with an unknown field gets the right error.
- Each write makes an `Activity`.
- Each example of a filter in the comments of the schema works.

### Done means proved

- **Each acceptance criterion of a PRD names how it is checked,** and each test names its criterion.
- `mise run criteria` lists all criteria with their tests and the last result: passed, failed, or no test. It is part of the
  report of each plan.
- One that needs a real library shows as "by `validate`", and is not counted as proved, because `criteria` does not run it.
- A criterion that needs a person is listed as not checked. No agent marks it as done.

## Alternatives considered

### A second parser as the judge

- Independent of DeadSync's. But where the two differ, we would follow DeadSync anyway.

### The game itself, without a screen

- It has no such mode. Its loading code is the part that decides what it shows. The rest is level 4.

### A real library in the repo

- Everybody could run level 3. But songs have owners.

## Consequences

- Level 3 needs somebody with a library, so it is not in CI.
- A new version of DeadSync can change what is right. The pin is raised in a commit of its own, with level 3
  ([ADR-0007](0007-build-on-deadsync.md)).
