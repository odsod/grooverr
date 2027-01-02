---
status: accepted
date: 2026-12-28
---

# ADR-0007: Build on DeadSync's code

## Context

- Grooverr must see songs, charts and scores exactly as the game does.
- DeadSync's crates build and work outside the game, with the same songs, hashes
  and scores ([research](../research/deadsync-code.md#crate-reuse)).
- DeadSync is GPL-3.0. `rssp`, its simfile parser, and `null-or-die`, its sync
  tool, are MIT.

## Decision

Where DeadSync has code for a file that we both read, use that code. Do not write
a second version.

| Crate                  | We use it to                                                                    |
| ---------------------- | ------------------------------------------------------------------------------- |
| `rssp`                 | Parse simfiles, hash charts, get statistics                                     |
| `deadsync-simfile`     | Scan `Songs/` folders and read `Pack.ini`                                       |
| `deadsync-score`       | Read score files                                                                |
| `deadsync-profile`     | Read and change `profile.ini`                                                   |
| `deadsync-import`      | Read the scores of ITGmania, StepMania and Project OutFox                       |
| `deadsync-chart`       | Types of the crates above                                                       |
| `deadsync-rules`       | Get the times of the notes for a preview                                        |
| `deadlib-audio-decode` | Get the length of the music, and its sound                                      |
| `null-or-die-core`     | Measure the sync, at the commit of DeadSync ([ADR-0051](0051-measured-sync.md)) |

What we take in other ways:

| Part of DeadSync                       | How                                                      |
| -------------------------------------- | -------------------------------------------------------- |
| File formats and names                 | Follow them ([ADR-0003](0003-upstream-formats-first.md)) |
| StepManiaOnline access, "Rip Packs"    | Read as a reference, write our own                       |
| Game, theme, input, audio, online play | Not used                                                 |

- `deadsync-online` is not a dependency. It keeps global state, its single-song
  download is private, and it needs the gameplay and input crates.
- We use only functions without global state, and none that writes files with login keys.
- **One adapter.** Only our crate `grooverr-deadsync` imports these crates. It turns what they
  read into the types of our schema ([ADR-0016](0016-code-structure.md#types)).
- **Pinned.** Each repo is pinned to one commit, and `rssp` to the commit that
  DeadSync uses. An update is a change of its own, with the system tests.
- **Fixes go upstream.** We do not keep a fork with our own changes.
- **License:** GPL-3.0, because we link GPL-3.0 crates.

## Alternatives considered

### Only `rssp`

- MIT, so the license stays open. We would write our own folder scan and score
  reader, and could then disagree with the game.

### Fork DeadSync

- We need a small part of it, and it changes often.

### Our own parsers

- Each difference from the game is a bug that a player sees.

## Consequences

- These crates have no stable API. An update can cost work.
- A score written by a newer DeadSync can need a newer pin.
- The server is in Rust ([ADR-0011](0011-rust.md)).
