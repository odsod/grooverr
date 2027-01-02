---
status: accepted
date: 2026-12-28
---

# ADR-0016: Code structure

## Context

- Agents write the code, and the maintainer reviews designs and not every line. A border
  that the compiler guards holds. A border in a document does not.
- The rules of Grooverr, such as what a sync correction is, are easy to test when they are
  apart from files, network and database.
- The [schema](../../proto/grooverr/v1/) says already what each thing is, with its fields, comments and rules.
- A crate is a hard border: it can use only the crates that it lists, and never in a circle. A module is a part of a
  crate. It hides what is not public, but modules can use each other.

## Decision

### Seven crates

```
crates/
├── grooverr/            the program: API, database, files, background work
├── grooverr-proto/      generated from the schema
├── grooverr-sites/   one module per website
├── grooverr-deadsync/   the adapter to DeadSync's crates
├── movement-rating/     how hard a chart is, from where the feet land
├── grooverr-core/       rules, and values that have one
└── grooverr-dwi/        converts a `.dwi` to an `.sm`
proto/                   the schema of the API
web/                     the web page
```

| Crate               | May use                                   | Must not have                                  |
| ------------------- | ----------------------------------------- | ---------------------------------------------- |
| `grooverr-proto`    | None of ours                              | Code written by hand                           |
| `grooverr-core`     | `proto`                                   | Files, network, database, clock, async code    |
| `movement-rating`   | None of ours                              | Any other crate                                |
| `grooverr-dwi`      | None of ours                              | Files, network, database, async code, DeadSync |
| `grooverr-deadsync` | `proto`, `core`, `dwi`, `movement-rating` | Network, database                              |
| `grooverr-sites`    | `proto`, `core`                           | Database, our folders, DeadSync                |
| `grooverr`          | All                                       | Rules that belong in `core`                    |

- `movement-rating` has another license, MIT ([ADR-0043](0043-movement-rating.md)).
- One more crate is only for tests: `deadsync-judge`, which uses DeadSync and nothing of ours
  ([ADR-0029](0029-validation.md)).
- A test reads the dependencies from Cargo and fails if one breaks this table.
- Add a crate only for a new border that the compiler must guard.

### Modules of the program

```
crates/grooverr/src/
├── song.rs          SongService: its calls, its SQL, and from row to message
├── library.rs       LibraryService
├── library/
│   └── refresh.rs   the long work: reads all packs
├── ...              one for each service
└── server/          what all share: start, login, access, validation, filters, errors, database, writing of files
```

- **One service of the schema is one module with its name,** and has all about it. So who knows the schema can find the
  code. [crates.io](../research/crates-io.md) and [Qdrant](../research/qdrant.md) also divide their calls like this.
- One struct, `App`, has what each call needs, and implements the traits that are generated from the services. So a method that is
  missing does not compile.
- **Work belongs to the resource that starts it,** also if it changes others: RefreshSongFolder is in `library/`, and saves
  what it reads with functions of `pack`, `song` and `chart`.
- **The order of the schema is the order of the code** ([ADR-0022](0022-api-schema.md#order)): a module uses only the
  resources before it, and `server/`. A test checks it. So a call of `playlist.rs` can use `song.rs`, and never the other way.
- **Filters are the one exception.** A function such as `in_playlist()` asks for something later. All of them are in
  `server/functions.rs`, with their SQL, so `song.rs` still knows nothing about playlists.
- To wake a later one is a signal and not a call: after a new download, the library is read again
  ([ADR-0028](0028-background-work.md)).
- What each method and module looks like is in [ADR-0027](0027-from-call-to-answer.md).

### Types

- **The generated types are the types of the program.** A `Song` is the message `Song` of the schema, from the database
  and the files to the answer. No crate has a type of its own that repeats a message.
- **One function for each resource makes the message from a row.** SQL stays inside its module, and so do columns that
  the API does not have, such as the size of a file or the hash of a password.
- What comes from DeadSync or a website is turned into our messages in its own crate. Their types do not leave it.
- **A type of our own is only for what the schema does not have:** a value with a rule, such as a chart hash or the parts
  of a path, and the state of work inside the server. It checks its value when it is made.
- A `match` on an enum names every case, so that a new case must be handled.

### Errors

- A failure from outside, such as a full disk or a website that is down, is a typed error.
  Each crate has its own. Only the API turns it into the stable code of
  [ADR-0013](0013-api.md).
- An error is never dropped. It is passed on, handled or logged.
- A panic is only for a bug of ours. `expect` states why it cannot happen. `unwrap` is
  forbidden outside tests.
- A panic in one request fails only that request, and shows as a health issue.

### Rules

- `unsafe` is forbidden in our crates. The lints do not apply to generated code.
- Turn off a lint only with `#[expect]` and a reason.
- Slow work with files or the database runs outside the async threads.
- One module makes all changes to files in `packs/` and profiles. It writes a new
  file and renames it.
- Comments say why. Every public item has one line that says what it is.

## Alternatives considered

### One crate

- Less setup, but nothing stops an agent from using the database in a rule.

### Many small crates, as in crates.io

- [crates.io](../research/crates-io.md) has 28 beside its main one. Our program is much
  smaller.

### Modules by subdomain, or a layer for the API

- The four parts of the [domain model](../domain-model.md) as folders, below a folder with the calls. But the schema has
  no subdomains, so everybody must learn a second way to divide the same things, and each resource has two places.

### A crate or a set of traits for each service

- The services share the database, the login and the files. So the borders would guard nothing, and one refresh would go
  through most of them.

### Our own types between the schema and the database

- The usual advice for large programs: the API can then change without the code. But each of about 30 fields of a song
  would be written two or three times, and copied each time. Here the API is the model
  ([ADR-0013](0013-api.md)), and a change of it should reach the code.

### No panics at all

- Every impossible case would need an error that nobody can act on. Bugs would be hidden.

## Consequences

- A change of a rule can be tested in `core` alone, in little time.
- A change of the schema breaks the code that uses it, and the compiler shows where.
- The generated types are plain: a path is a text, and a field can be not set. So the API checks each request before
  the rest of the code sees it.
- The code depends on `buffa`, which makes the types. To change it would touch all crates.
