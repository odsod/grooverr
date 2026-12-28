# ADR-0007: Rust, with DeadSync's parsing crates

## Status

Proposed

## Date

2026-12-28

## Context

- Grooverr must see songs, charts and scores exactly as the game does.
- DeadSync's crates build and work outside the game, with the same songs, hashes
  and scores ([research](../research/deadsync.md#crate-reuse)).
- DeadSync is GPL-3.0. `rssp`, its simfile parser, is MIT.

## Decision

- Write the server in Rust.
- Use these crates as they are:

| Crate              | For                                  |
| ------------------ | ------------------------------------ |
| `rssp`             | Parse simfiles, hash charts, stats   |
| `deadsync-simfile` | Scan `Songs/` folders and `Pack.ini` |
| `deadsync-score`   | Read score files                     |

- Do not use `deadsync-online`. It keeps global state, its single-song download
  is private, and it needs the gameplay and input crates. Read it as a
  reference for our own source code.
- Pin one commit. Only one crate of ours imports DeadSync, so an upstream
  change touches one place.
- License: GPL-3.0, because we link GPL-3.0 crates.

## Alternatives considered

### Only `rssp`

- MIT, so the license stays open. We would write our own folder scan and score
  reader, and could then disagree with the game.

### Keep Python and call the `rssp` program

- Scores and `Pack.ini` need a second implementation.

### Fork DeadSync

- We need a small part of it, and it changes often.

## Consequences

- DeadSync's crates are internal and have no stable API. An update can cost
  work.
- A score written by a newer DeadSync can need a newer pin.
