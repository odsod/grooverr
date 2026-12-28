# ADR-0007: Rust, to share code with DeadSync

## Status

Proposed

## Date

2026-12-28

## Context

- Grooverr must see songs, charts and scores exactly as the game does.
- DeadSync's crates build and work outside the game, with the same songs, hashes
  and scores ([research](../research/deadsync.md#crate-reuse)).
- The tools around DeadSync are in Rust too: `rssp` for simfiles and `null-or-die`
  for sync.
- DeadSync is GPL-3.0. `rssp`, its simfile parser, and `null-or-die` are MIT.

## Decision

- Write the server in Rust. The reason is shared code: the game and the server
  then agree, because they run the same parser. A fix can go upstream and help
  both.
- Use these crates as they are:

| Crate              | For                                                |
| ------------------ | -------------------------------------------------- |
| `rssp`             | Parse simfiles, hash charts, stats                 |
| `deadsync-simfile` | Scan `Songs/` folders and `Pack.ini`               |
| `deadsync-score`   | Read score files                                   |
| `null-or-die-core` | Measure sync ([ADR-0010](0010-sync-correction.md)) |

- Do not use `deadsync-online`. It keeps global state, its single-song download
  is private, and it needs the gameplay and input crates. Read it as a
  reference for our own source code.
- Pin each repo to one commit, and use the `rssp` commit that DeadSync uses. Only
  one crate of ours imports them, so an upstream change touches one place.
- License: GPL-3.0, because we link GPL-3.0 crates.

## Alternatives considered

### Only `rssp`

- MIT, so the license stays open. We would write our own folder scan and score
  reader, and could then disagree with the game.

### Another language, such as Go or Python

- We would write the parser, chart hash, `Pack.ini` and score reader again, or
  call Rust programs for each. A second implementation can disagree with the
  game.

### Fork DeadSync

- We need a small part of it, and it changes often.

## Consequences

- DeadSync's crates are internal and have no stable API. An update can cost
  work.
- A score written by a newer DeadSync can need a newer pin.
