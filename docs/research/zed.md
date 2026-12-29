---
date: 2026-12-28
sources:
  - https://github.com/zed-industries/zed
---

# Zed

- Repo: https://github.com/zed-industries/zed @ `653d9b9f` (read 2026-12-28: the first
  part of `AGENTS.md`). A code editor in Rust.

## Rules for agents

- Correct and clear comes before fast.
- Avoid functions that panic, such as `unwrap`. Take care with indexes.
- Never drop an error with `let _ =`. Pass it on, handle it or log it. Errors must reach
  the user interface.
- Comments say why, never what.
- Prefer existing files over many small new ones. Full words for names.
