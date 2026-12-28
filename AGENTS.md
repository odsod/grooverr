# grooverr: Agent Instructions

The maintainer reviews designs and interfaces, not every line of code. The PRDs
and ADRs are the source of truth, and code follows them.

Read first:

- [`docs/AGENTS.md`](docs/AGENTS.md): the kinds of documents and their rules.
- [ADR-0002](docs/adr/0002-high-level-architecture.md): goals, terms, principles
  and capabilities.
- [Domain model](docs/domain-model.md): the things in grooverr and how they relate.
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
- Name a third-party tool as an example ("a sync tool, such as Syncthing"),
  unless it is part of a contract, as DeadSync is.
- Format Markdown with `oxfmt`, and the schema with `mise run format`. `mise run check` checks the
  schema.
- A new convention for the API goes into an ADR, and into a rule of
  [`buf-plugin-grooverr`](tools/buf-plugin-grooverr/README.md) if a machine can check it. Do not turn a rule
  off to get past it: correct the schema, or change the convention.
