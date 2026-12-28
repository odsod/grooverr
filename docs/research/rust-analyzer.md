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
