---
date: 2026-12-28
sources:
  - https://blog.rust-lang.org/2025/09/01/rust-lld-on-1.90.0-stable
  - https://nnethercote.github.io/perf-book/build-configuration.html
  - https://goals.rust-lang.org/2026/roadmap-fast-builds.html
  - https://nexte.st
---

# Rust toolchain

Checked 2026-12-28. Stable Rust: 1.101.0.

## Speed of the feedback loop

A small test program with `axum`, `tokio`, `utoipa`, `rusqlite` (with SQLite built in),
`reqwest`, `scraper`, `serde`, `jiff` and `tracing`: 245 packages, one route, one test. On
a computer with 32 threads. Each value is one run, downloads not included.

| Command                      | First run | After a change of `main.rs` |
| ---------------------------- | --------- | --------------------------- |
| `cargo check --tests`        | 8.0 s     | 0.15 s                      |
| `cargo test`                 | 7.2 s     | 0.28 s                      |
| `cargo clippy --all-targets` | 0.3 s     | 0.15 s                      |

- `clippy` ran after `check`, and used its results.
- The change only touched the file. Real code will be slower. DeadSync's crates were not
  part of this.
- The build folder was 929 MB. Each working copy has its own.

## What makes builds faster

- **Linker:** `lld` is the default on 64-bit Linux
  [since Rust 1.90](https://blog.rust-lang.org/2025/09/01/rust-lld-on-1.90.0-stable). No
  setting is needed.
- **Cranelift**, a faster compiler for development builds, still needs nightly Rust
  ([performance book](https://nnethercote.github.io/perf-book/build-configuration.html)).
- `cargo check` and `cargo test` do not share their work. This is a
  [goal for 2026](https://goals.rust-lang.org/2026/roadmap-fast-builds.html).

## cargo-nextest

- https://nexte.st, 0.9.154. Runs each test in its own process, and tests of all programs
  at the same time.
- Its own [benchmarks](https://nexte.st/docs/benchmarks/) show 1.4 to 3.4 times the speed
  of `cargo test`.
- It does not run tests in documentation comments. They need `cargo test --doc`.

## Libraries compared

Versions and dates from crates.io. "Downloads" is the last 90 days, in millions.

| For        | Library         | Version | Released   | Downloads |
| ---------- | --------------- | ------- | ---------- | --------- |
| Web server | `axum`          | 0.8.9   | 2026-04-14 | 221       |
|            | `actix-web`     | 4.25.0  | 2026-12-24 | 15        |
|            | `poem`          | 3.1.12  | 2025-07-28 | 1         |
| OpenAPI    | `utoipa`        | 6.0.0   | 2026-09-22 | 31        |
|            | `aide`          | 0.15.1  | 2026-04-14 | 3         |
| Database   | `rusqlite`      | 0.44.0  | 2026-12-10 | 95        |
|            | `sqlx`          | 0.9.1   | 2026-11-18 | 77        |
|            | `diesel`        | 2.4.1   | 2026-12-04 | 15        |
| Errors     | `thiserror`     | 2.0.27  | 2026-12-28 | 713       |
|            | `anyhow`        | 1.0.105 | 2026-11-23 | 385       |
|            | `snafu`         | 0.9.2   | 2026-07-21 | 32        |
| Dates      | `jiff`          | 1.1.1   | 2026-12-09 | 202       |
|            | `chrono`        | 0.4.46  | 2026-12-10 | 311       |
| Tests      | `insta`         | 1.49.0  | 2026-10-03 | 52        |
|            | `proptest`      | 1.12.0  | 2026-10-10 | 111       |
|            | `wiremock`      | 0.6.5   | 2025-08-24 | 47        |
| Checks     | `cargo-deny`    | 0.22.3  | 2026-12-03 | 3         |
|            | `cargo-machete` | 0.10.1  | 2026-11-16 | 1         |

## Not found

- Web searches gave many blog posts about Rust with agents, but no measurements that a
  setup makes agents faster or better.
