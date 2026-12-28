# ADR-0016: Code structure

## Status

Proposed

## Date

2026-12-28

## Context

- Agents write the code, and the maintainer reviews designs and not every line. A border
  that the compiler guards holds. A border in a document does not.
- The rules of grooverr, such as what a sync correction is, are easy to test when they are
  apart from files, network and database.

## Decision

### Five crates

```
crates/
├── grooverr/            the program: API, database, files, background work
├── grooverr-proto/      generated from the schema
├── grooverr-sources/    one module per website
├── grooverr-deadsync/   the adapter to DeadSync's crates
└── grooverr-core/       terms and rules
proto/                   the schema of the API
web/                     the web page
```

| Crate               | May use                | Must not have                               |
| ------------------- | ---------------------- | ------------------------------------------- |
| `grooverr-core`     | No other crate of ours | Files, network, database, clock, async code |
| `grooverr-proto`    | No other crate of ours | Code written by hand                        |
| `grooverr-deadsync` | `core`                 | Network, database                           |
| `grooverr-sources`  | `core`                 | Database, our folders, DeadSync             |
| `grooverr`          | All                    | Rules that belong in `core`                 |

- A test reads the dependencies from Cargo and fails if one breaks this table.
- `grooverr` and `grooverr-core` have one module per subdomain in
  [ADR-0019](0019-domain-model.md), with the same names. A module uses only the subdomains
  that its own one knows about.
- Add a crate only for a new border that the compiler must guard.

### Types

- **Each kind of value has its own type:** chart hash, pack name, player, offset. A type
  checks its value when it is made, so a value that exists is valid.
- Types of the API, of the database and of DeadSync stay in their own layer. `core` types
  go between them.
- A `match` on our own types names every case, so that a new case must be handled.

### Errors

- A failure from outside, such as a full disk or a website that is down, is a typed error.
  Each crate has its own. Only the API turns it into the stable code of
  [ADR-0013](0013-api.md).
- An error is never dropped. It is passed on, handled or logged.
- A panic is only for a bug of ours. `expect` states why it cannot happen. `unwrap` is
  forbidden outside tests.
- A panic in one request fails only that request, and shows as a problem in `health`.

### Rules

- `unsafe` is forbidden in our crates. The lints do not apply to generated code.
- Turn off a lint only with `#[expect]` and a reason.
- Slow work with files or the database runs outside the async threads.
- One module makes all changes to files in `packs/`, projections and profiles. It writes a new
  file and renames it.
- Comments say why. Every public item has one line that says what it is.

## Alternatives considered

### One crate

- Less setup, but nothing stops an agent from using the database in a rule.

### Many small crates, as in crates.io

- [crates.io](../research/crates-io.md) has 28 beside its main one. Our program is much
  smaller.

### No panics at all

- Every impossible case would need an error that nobody can act on. Bugs would be hidden.

## Consequences

- A change of a rule can be tested in `core` alone, in little time.
- Values are converted between layers. This is more code, but simple code.
