---
date: 2026-12-28
sources:
  - https://github.com/rust-lang/crates.io
---

# crates.io

- Repo: https://github.com/rust-lang/crates.io @ `29d440ff` (studied 2026-12-28 by
  reading documents and some code; nothing was run). License: MIT or Apache-2.0.
- The package site of Rust: a Rust server with a public API, a web page and background
  work.

## Shape

- One program with subcommands: server, background worker and administration.
- The page is a single-page app, built to static files and served by the server. It uses
  the same public API as other clients, with a typed client made from the OpenAPI file.
- One main crate, and 28 small ones in a flat `crates/` folder: one per outside service or
  clear job, such as `crates_io_tarball` and `crates_io_worker`.
- `src/controllers/` has one file or folder for each resource, such as `keyword.rs` and `krate/`.
- PostgreSQL through `diesel`. The job queue is a table in the database. A job can run
  twice without harm.

## Libraries

`axum`, `tokio`, `tower-http`, `utoipa` with `utoipa-axum`, `reqwest`, `serde`, `jiff`,
`tracing`, `thiserror` for errors of one domain, and `anyhow` for the rest. Tests use
`insta` and `mockall`. All versions are exact (`=1.2.3`).

## API

- `docs/API-DESIGN.md` holds the conventions. All public paths are under `/api/v1/`.
- The OpenAPI file is a saved snapshot in the tests. A change of the API shows in the diff.
- `openapi-typescript` 7.13.0 makes the TypeScript types from that snapshot, and
  `openapi-fetch` 0.17.0 calls the API. A test fails if the types are old. The repo uses
  TypeScript 6.0.3, not 7.

## Checks

- CI: `cargo fmt`, `clippy`, `cargo doc`, `cargo deny`, the tests with `cargo insta`
  (unused snapshots fail), a check of database migrations, and `zizmor` for workflows.
- Page: ESLint, Prettier, type check, Vitest, and Playwright with checks for
  accessibility.
- `clippy.toml` can forbid a function and name the right one. They use it to replace
  `tokio::task::spawn_blocking` with their own wrapper.
- Development builds keep only line tables for debugging, "to keep incremental builds
  fast".

## Tests

- All tests of the server are one test program, `src/tests/mod.rs`.
- `TestApp` makes a complete app for each test, with its own database schema, users who
  are logged in, and fakes for storage, email and outside services. A test sends requests
  as one of those users.

## Rules for agents

`AGENTS.md`, 228 lines: a map of the repo, the exact commands, conventions, and links to
the documents for API, logs and architecture. Among the rules: `#[expect]` instead of
`#[allow]`, snapshots for API answers, and a comment for each new type and function.
