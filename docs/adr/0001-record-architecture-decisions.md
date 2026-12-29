---
status: accepted
date: 2026-12-28
---

# ADR-0001: Record architecture decisions

## Context

- Agents write the code. The maintainer reviews features and interfaces.
- Without a written reason, agents argue settled decisions again or undo them
  by accident.

## Decision

- Write the design before the code, in four kinds of documents: PRDs for
  behavior, ADRs for design, research for evidence, and plans for everything
  temporary.
- ADRs are evergreen. They hold principles and strategy, never open questions or
  progress.
- [`docs/AGENTS.md`](../AGENTS.md) has the format and the rules.

## Alternatives considered

### Code only

- Code shows what the system does, not why, and not what we rejected.

### One design document

- Each edit loses the old reasons and the rejected options.

## Consequences

- Each interface change costs a short ADR, so the maintainer sees it.
- A reader of an ADR must look in the plan to see what is still undecided.
