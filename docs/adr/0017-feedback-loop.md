---
status: accepted
date: 2026-12-28
---

# ADR-0017: Feedback loop

## Context

- An agent works in rounds: change, check, correct. The quality of its work depends on how
  soon and how clearly it sees a mistake.
- Several agents can work on one computer at the same time.
- Rust projects with rules for agents agree on the main points: narrow tests first,
  snapshots, and few exceptions ([uv](../research/uv.md), [ruff](../research/ruff.md),
  [rust-analyzer](../research/rust-analyzer.md)).

## Decision

### Four commands

| When             | Command                | Answers                                 | Limit |
| ---------------- | ---------------------- | --------------------------------------- | ----- |
| After an edit    | `mise run check`       | Does it compile, and do the lints pass? | 5 s   |
| During work      | `mise run test <name>` | Does this behavior work?                | 10 s  |
| To see it work   | `mise run dev`         | A running server with test data         | 10 s  |
| Before each push | `mise run build`       | Everything, server and web page         | 60 s  |

- The commands cover the server, the web page and the schema. `check` also makes the code
  from the schema again ([ADR-0023](0023-protobuf-schema.md)).
- What CI runs: see [ADR-0041](0041-checks-of-a-change.md).
- The limits are for a second run on a normal developer computer. A command that is over
  its limit is a bug.
- Output is short when all is well. A failure says what is wrong and where.

### `mise run dev`

- Makes a new temporary folder with test songs, players, users and an API key, and prints
  the address and the key.
- An agent uses it with `curl` or a browser, as a person would. It never needs a real
  library.

### Tests

- **Through the API first.** Most tests start a complete server and use only its API and
  its files. They name the acceptance criterion that they check.
- Rules in `grooverr-core` have unit tests beside the code, with random input where it
  helps.
- **Each test is alone:** its own folder, database and port. Tests run at the same time, in
  any order, and beside other agents.
- **No internet.** Indexers are tested against saved answers from a fake website. A separate
  command, which is not part of the gate, checks the real sites.
- **DeadSync is the judge.** Files that we write are read back with DeadSync's own code
  ([ADR-0029](0029-validation.md)).
- All tests through the API are one test program, because each program is linked again.
- Test songs are made by us, or have a license that allows it.

### Saved answers

- API answers are saved in the repo. A change of them shows in the diff, as a change of the schema
  does, where the maintainer can review it.
- An agent reads each changed answer before it accepts it. An unused one fails the gate.

### Rules for work

- A bug starts with a test that fails.
- A test checks behavior. It does not repeat the code.
- A rule that a tool can check is a check in the gate, not a sentence in `AGENTS.md`.
- A failed check is never assumed to be an old one.

## Alternatives considered

### Mostly unit tests with mocks

- They run fast, but they check the parts and not the behavior. They also break when an
  agent changes the inside of the code.

### Checks only in CI

- The answer comes minutes later, and the agent has gone on by then.

### Nightly Rust with a faster compiler

- Faster builds ([research](../research/rust-toolchain.md)), but nightly can break at any
  update.

## Consequences

- The test server, test songs and fake websites are built first, before the features.
- The time limits need care as the code grows.
