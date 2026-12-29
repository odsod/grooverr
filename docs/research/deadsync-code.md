---
date: 2026-12-28
sources:
  - https://github.com/pnn64/deadsync
---

# DeadSync: code

How the project is built, and what we can reuse. Studied 2026-12-28. Overview and version: [DeadSync](deadsync.md).

## How it is built

Read on 2026-12-28 at commit `c0bff877`. Counts are text searches in `crates/` and `src/`,
tests included, so they are rough.

- Edition 2024, Rust 1.100 or newer. 82 crates in one flat folder, `crates/`.
- **Three layers**, by crate name: `deadlib-*` (engine), `deadsync-*` (game) and
  `deadsync-theme-*` (themes). Dependencies point down only. A test reads the output of
  Cargo and fails if a crate breaks this (`tests/layer_dependencies.rs`).
- **No packages from crates.io.** A test enforces it. The project has its own HTTP, TLS,
  JSON, zip, logging and hashing. The old packages stay in `tools/` to compare results.
- No async code. Work in the background uses threads.
- Errors are enums written by hand, or often a plain `String` (about 600 signatures).
- About 4,900 uses of `unsafe`, mostly for speed and drivers.
- About 13,600 tests. Many compare results with ITGmania ("parity").
- Lints: the `perf` group of Clippy per crate. No `rustfmt` or toolchain file.
- The workflows on GitHub build releases. None of them runs `cargo test`.
- Its rules for contributors: direct Rust, small functions, short names, `Result` for
  failures from outside, panic only for bugs, test behavior and not details.

`write_atomic` in `deadlib-platform` writes a file beside the target, syncs it and renames
it. A new file gets private permissions, so another user, such as a sync tool, cannot read
it.

## Crate reuse

Method: two small programs that use the crates by path, run read-only against a
library of about 10,000 songs on a network disk, with 16 threads.

| Test                                      | Result                          |
| ----------------------------------------- | ------------------------------- |
| Packages in the build, `deadsync-simfile` | 20, all from DeadSync or `rssp` |
| Release build                             | 8 s                             |
| Scan of the folders                       | All songs found, no failures    |
| Time, first run                           | 5.2 s scan, 22.2 s parse        |
| Time, second run                          | 3.5 s scan, 2.2 s parse         |
| Songs with no usable steps                | Fewer than 1 in 1,000           |
| Score files                               | All read, more than 100         |

- Hashes were compared with an index made by an older `rssp`. Every
  `dance-single` and `dance-double` hash was the same. Most `dance-couple`
  and `dance-routine` charts had a new hash.
- `deadsync-online` builds without the game and parses the pack catalogue. Its
  public functions use global state, its single-song download is private to the
  crate, and it needs `deadsync-gameplay` and `deadsync-input`.

## Crossovers and other counts of technique

Read and tested on 2026-12-28, `rssp` commit `602e08d`, with 122 charts from test files of other projects.

- `rssp::analyze` gives `tech_counts` for each chart: crossovers (half, full), footswitches (up, down),
  sideswitches, jacks, brackets and doublesteps. It works out which foot takes each arrow.
- DeadSync calculates them when it reads a song, and keeps them in its cache. ITGmania does the same, in
  `#TECHCOUNTS` of its cache file. They are never in the simfile.
- **Only for `dance-single` and `dance-double`.** For others, such as `pump-single`, all counts are 0. That
  means "not known" and not "none".
- Reading all 122 charts took 56 ms with the counts and 20 ms without.
- Not compared with the counts of ITGmania.
