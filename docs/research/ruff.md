---
date: 2026-12-28
sources:
  - https://github.com/astral-sh/ruff
---

# Ruff

- Repo: https://github.com/astral-sh/ruff @ `a9021780` (read 2026-12-28: only the first
  half of `AGENTS.md`).
- A Python linter and a type checker in Rust, by Astral.

## Rules for agents

- Tests run with `cargo nextest`, per crate (`-p`) or per file. `cargo test` is the
  fallback.
- Snapshots are updated by the test run, and then each change must be reviewed.
- Tests that need events from the operating system are left out, because the sandbox of an
  agent may not deliver them.
- Text is written for its later reader. No history of the session.
- Special knowledge, such as threat models, is in `.agents/` and linked.
