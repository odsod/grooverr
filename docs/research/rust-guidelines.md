---
date: 2026-12-28
sources:
  - https://microsoft.github.io/rust-guidelines/
  - https://github.com/microsoft/rust-guidelines
---

# Pragmatic Rust Guidelines

- Site: https://microsoft.github.io/rust-guidelines/
- Repo: https://github.com/microsoft/rust-guidelines @ `28f83063`, last change 2026-11-30
  (read 2026-12-28: the checklist, and the chapters "Universal", "Correctness" and "AI" in
  part). License: MIT.
- Rules by Microsoft for Rust code, each with an ID, such as `M-PANIC-ON-BUG`.
- One file with all rules is made for agents: about 34,000 tokens by their count.

## Relation to other guides

- It builds on the official Rust API Guidelines, the Rust Style Guide and Rust Design
  Patterns, and asks to read those too.
- The [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/) are written for
  libraries that are published. Last change of the repo: 2025-07-08.

## Rules that matter for a server

| Rule                     | Says                                                                                                    |
| ------------------------ | ------------------------------------------------------------------------------------------------------- |
| `M-STATIC-VERIFICATION`  | A list of lints to copy: most groups of Clippy, with `pedantic`, and 20 or so more. Also a set of tools |
| `M-LINT-OVERRIDE-EXPECT` | Turn off a lint with `#[expect]` and a reason                                                           |
| `M-STRONG-TYPES`         | Use the proper type, not a plain string or number                                                       |
| `M-PANIC-ON-BUG`         | A bug that is found is a panic, not an error                                                            |
| `M-APP-ERROR`            | An application may use `anyhow`                                                                         |
| `M-SMALLER-CRATES`       | If in doubt, split the crate                                                                            |
| `M-MIMALLOC-APPS`        | Use the `mimalloc` allocator in applications                                                            |

- A server may catch a panic per request, but should still ask for a restart, because the
  state can be wrong after it.

## Rules about agents

- Code that looks like most Rust code is easier for agents. Types and compiler checks help
  them most.
- Tests must check behavior. Agents often write tests that repeat the code
  (`M-TAUTOLOGICAL-TESTS`).
- Comments describe the result, not how the change was made
  (`M-NO-META-DESIGN-DOCUMENTATION`).
- One path to each type. Agents often leave old paths behind (`M-SINGLE-ITEM-PATH`).
