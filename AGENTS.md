# Grooverr: Agent Instructions

The maintainer reviews designs and interfaces, not every line of code. The PRDs
and ADRs are the source of truth, and code follows them.

Read first:

- [`docs/AGENTS.md`](docs/AGENTS.md): the kinds of documents and their rules.
- [ADR-0002](docs/adr/0002-high-level-architecture.md): goals, terms, principles
  and capabilities.
- [Domain model](docs/domain-model.md): the things in Grooverr and how they relate.
- For the API: [ADR-0013](docs/adr/0013-api.md), [ADR-0022](docs/adr/0022-api-schema.md), and the
  one or two [AEPs](docs/aep/README.md) that your change needs.
- The active plan in [`docs/plans/`](docs/plans/): what is open, what is next and
  what is not allowed yet.

## Rules

- Write no code that lacks a PRD or an ADR behind it. If the design is missing,
  propose it there first.
- **Keep it simple.** Propose the 80/20 solution first. Name what it leaves out, and why that
  is fine for now.
- **Keep it general.** This is an open source project. Write nothing about one
  person's setup: no names, hosts, devices, addresses, private repos or
  measurements of a private network.
- **The name is Grooverr,** with a capital, in all text, comments and messages. `grooverr` is only for the command, the image, paths
  and names in code.
- Name a third-party tool as an example ("a sync tool, such as Syncthing"),
  unless it is part of a contract, as DeadSync is.
- Format Markdown with `oxfmt`, and all else with `mise run format`. The commands are in
  [ADR-0017](docs/adr/0017-feedback-loop.md#four-commands). `mise run build` must pass before each push.
- A new convention for the API goes into an ADR, and into a rule of
  [`buf-plugin-grooverr`](tools/buf-plugin-grooverr/README.md) if a machine can check it. Do not turn a rule
  off to get past it: correct the schema, or change the convention.

## Code

- **Plain code wins over clever code.** Few generics, few macros of our own, no trait with one implementation, short functions with
  clear names.
- **No mirror types.** The types generated from the schema are the types of the program.
- **One place for each fact.** The schema says what a call takes and who can make it. The code reads that, and does not say it again.
- **The same everywhere.** A new module looks like its model ([ADR-0027](docs/adr/0027-from-call-to-answer.md#the-model-to-copy)). A
  better way replaces all of them at once.
- **Something special is a sign of a wrong shape.** First look for the shape in which the special case goes away.
- **Invent as little as possible.** First look for a standard, then for what DeadSync, Sonarr or crates.io do.
- Unknown is not the same as empty, zero or missing. Say which one it is.
- No test, lint or limit is turned off or made weaker to get something through.
- Backwards compatibility does not matter yet. Old ways are removed, not kept beside the new one.
