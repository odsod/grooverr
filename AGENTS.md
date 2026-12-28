# grooverr: Agent Instructions

The maintainer reviews designs and interfaces, not every line of code. The PRDs and
ADRs are the source of truth, and code follows them.

Read first:

- [ADR-0001](docs/adr/0001-record-architecture-decisions.md): how we record
  decisions.
- [ADR-0002](docs/adr/0002-high-level-architecture.md): goals, terms,
  principles and capabilities.
- [`docs/plans/`](docs/plans/README.md): the active plan says what is open, what
  is next and what is not allowed yet.

## Where things are

| Path              | Holds                                                            |
| ----------------- | ---------------------------------------------------------------- |
| `docs/prd/`       | What a player sees, with acceptance criteria. One per capability |
| `docs/adr/`       | Design decisions, numbered                                       |
| `docs/plans/`     | What is temporary: open questions, order of work, progress       |
| `docs/research/`  | Evidence: source studies and measurements, with date and commit  |
| `.agents/skills/` | Repo skills (`prd`)                                              |

## Rules

- Write no code that lacks a PRD or an ADR behind it. If the design is
  missing, propose it there first.
- ADRs are evergreen, and PRDs describe behavior. Put open questions and progress
  in the plan.
- Only the maintainer accepts a PRD or an ADR. Agents write `Draft` and `Proposed`.
- **Keep it general.** This is an open source project. Write nothing about one
  person's setup: no names, hosts, devices, addresses, private repos or
  measurements of a private network.
- Name a third-party tool as an example ("a sync tool, such as Syncthing"),
  unless it is part of a contract, as DeadSync is.
- Format Markdown with `oxfmt`.
