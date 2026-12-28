# ADR-0001: Record architecture decisions

## Status

Proposed

## Date

2026-12-28

## Context

- Agents write the code. The maintainer reviews features and interfaces.
- Without a written reason, agents argue settled decisions again or undo them
  by accident.

## Decision

Keep four kinds of documents:

| Kind     | Answers                                        | Lifetime                             |
| -------- | ---------------------------------------------- | ------------------------------------ |
| PRD      | What does a player do, see and get?            | Living: edit in place                |
| ADR      | How is it built, and why this way?             | Fixed when accepted, then superseded |
| Research | What did we read or measure, when, and how?    | Point in time                        |
| Plan     | What is open, what is next, and what happened? | Temporary: deleted when done         |

### When to write an ADR

- A decision that is expensive to reverse.
- A contract: a path, a file format, an API, a process boundary.
- A choice of runtime, dependency or external service.
- A plausible alternative that we reject on purpose.

Implementation details do not get an ADR.

### Format

- File: `docs/adr/NNNN-<slug>.md`. One decision, about one page.
- Sections: Status, Date, Context, Decision, Alternatives considered,
  Consequences.
- ASD-STE100 Simplified Technical English. Bullets over prose. No em dashes.
- Link the evidence in `docs/research/`. Do not copy measurements.

### Keep ADRs evergreen

An ADR holds principles and strategy that stay true. It has no open questions,
progress, dates of events, proposals to confirm or facts about today's setup.
Those go in a plan. A question moves into an ADR when it is answered, as a
decision.

### Lifecycle

`Proposed` → `Accepted` → `Superseded by ADR-NNNN` or `Deprecated`

- **Proposed:** open for discussion. Edit freely.
- **Accepted:** the maintainer approved it. After that, change only the status.
- Never delete an ADR.

### Rules for agents

- Read the ADRs for an area before you change it.
- A change that contradicts an accepted ADR needs a new ADR first. Stop for the
  maintainer's approval.
- Change the document and the code that implements it in the same commit.

## Alternatives considered

### Code only

- Code shows what the system does, not why, and not what we rejected.

### One design document

- Each edit loses the old reasons and the rejected options.

## Consequences

- Each interface change costs a short ADR, so the maintainer sees it.
- A reader of an ADR must look in the plan to see what is still undecided.
