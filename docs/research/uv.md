---
date: 2026-12-28
sources:
  - https://github.com/astral-sh/uv
---

# uv

- Repo: https://github.com/astral-sh/uv @ `26bb5c78` (read 2026-12-28: only `AGENTS.md`).
- A Python package manager in Rust, by Astral.

## Rules for agents

- Prefer integration tests over unit tests, and run single tests rather than all.
- Check first if a test for the behavior exists. Do not repeat a test for each option.
- Prefer `insta` snapshots of the output over checks of parts of it.
- Avoid `panic!`, `unwrap` and exceptions to Clippy. Prefer `#[expect]` over `#[allow]`.
- Prefer a `match` that names every case, so that a new case must be handled.
- Never assume that a warning or a failed test was there before.
- Update one dependency at a time, never the whole lock file.
- Comments and descriptions must make sense to a reader who has not seen the conversation.
