---
date: 2026-12-28
sources:
  - https://github.com/rust-lang/rust-analyzer
  - https://rust-analyzer.github.io/book/contributing/style.html
---

# rust-analyzer

- Repo: https://github.com/rust-lang/rust-analyzer @ `49d15658` (read 2026-12-28:
  `AGENTS.md`). The language server for Rust.
- A flat `crates/` folder. One of its authors
  [recommends this](https://matklad.github.io/2021/08/22/large-rust-workspaces.html) for
  projects from 10,000 to 1,000,000 lines, and
  [one program for all integration tests](https://matklad.github.io/2021/02/27/delete-cargo-integration-tests.html),
  because each file in `tests/` is linked again. In Cargo, that made compiling the tests 3
  times faster.

## Rules for agents

- Start with the narrowest test, then the tests of the crate. Widen when the change crosses
  crates.
- First a small test that shows the bug, then the fix.
- A new public item, or a new dependency, is a change of the architecture.
- Find the nearest existing code and its tests before writing new code.
- Wrong input must never cause a panic.

## Style guide

- Page: https://rust-analyzer.github.io/book/contributing/style.html (read 2026-12-28, in part)
- Short, with a good and a bad example and a reason for almost every rule. Made for one application, not for libraries.
- [Apollo's handbook](https://github.com/apollographql/rust-best-practices) also refers to it.

What it decides that `cargo fmt` and Clippy leave open:

| About           | Says                                                                                              |
| --------------- | ------------------------------------------------------------------------------------------------- |
| Order in a file | Public before private, types before functions, the most important first                           |
| Imports         | Groups: `std`, other crates, our crate. `crate::` before `super::`. No re-exports by default      |
| Names           | Long and boring, as the type in lower case: `global_state: GlobalState`. The same few short forms |
| Parameters      | What is only handed on, such as a connection, comes first                                         |
| Functions       | No object that exists only to do one thing. Two functions, not one with a `bool`                  |
| Control flow    | The caller decides with `if`, not the function. `if` and `for` before long chains of combinators  |

Not for us: its own types for paths, and `anyhow::Result` everywhere.
