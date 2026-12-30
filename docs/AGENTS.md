# Docs: Agent Instructions

| Kind         | Path                         | Answers                                        | Lifetime                             |
| ------------ | ---------------------------- | ---------------------------------------------- | ------------------------------------ |
| PRD          | `prd/<capability>.md`        | What does a player do, see and get? Why?       | Living: edit in place                |
| ADR          | `adr/NNNN-<slug>.md`         | How is it built, and why this way?             | Fixed when accepted, then superseded |
| Domain model | `domain-model.md`            | What things are there, and how do they relate? | Living: edit in place                |
| Research     | `research/<subject>.md`      | What did we read or measure, when, and how?    | Point in time                        |
| API rules    | `aep/`                       | What does the API standard say?                | A copy: `mise run aep:update`        |
| Plan         | `plans/YYYY-MM-DD-<slug>.md` | What is open, what is next, and what happened? | Deleted 60 days after it is done     |

**PRD or ADR?** If a player can observe it without reading code or files, it is
PRD. The order of a playlist is PRD. Its file format is ADR.

## All documents

- **These documents are for the people and agents who build Grooverr.** Who uses it reads the README and the
  [guides](../guides/), and no text for them sends them to an ADR or a PRD.
- ASD-STE100 Simplified Technical English: short sentences, active voice, plain
  verbs. Bullets over prose. No em dashes.
- Use the terms of [ADR-0002](adr/0002-high-level-architecture.md) and the
  [domain model](domain-model.md).
- State only what an ADR, the maintainer or research supports. Put the rest in
  the plan as an open question.
- Say each thing once, and link to it.
- Draw diagrams in Mermaid, inside the document. One diagram shows one thing, with about
  seven boxes at most, or seven frames in a map. Split a larger one into a map and its parts. Render it and look at it
  before you publish.
- Only the maintainer accepts a PRD or an ADR.
- Change a document and the code that implements it in the same commit.

## Frontmatter

Each PRD, ADR, plan and research note starts with YAML that says its state, so that a tool can search it. New text does not repeat it.

| Key       | In                  | Is                                                                                                      |
| --------- | ------------------- | ------------------------------------------------------------------------------------------------------- |
| `status`  | PRD, ADR, plan      | One of the values of its kind below, in lower case                                                      |
| `date`    | ADR, research       | When it was decided, or first studied                                                                   |
| `updated` | PRD                 | The last change of what it promises                                                                     |
| `done`    | Plan that has ended | When it was done or dropped                                                                             |
| `design`  | PRD, plan           | The documents that it builds on, as paths from its folder                                               |
| `sources` | Research            | A list of the sites, repos and pages that it was read from. The versions and the method are in the text |

- To find the active plans: `rg -l '^status: active' docs/plans`.
- The domain model has none, because it has no state. The AEPs are copies.

## PRD

One per capability in ADR-0002, at most about 120 lines.

```markdown
---
status: draft | accepted
updated: YYYY-MM-DD
design:
  - ../adr/NNNN-<slug>.md
---

# PRD: <Capability>

## Problem

## Behavior

- <Trigger> → <what the player sees or gets>.

### When something fails

## Acceptance criteria

1. **AC-1** <Measurable statement>. _Check: system test | page flow | manual | bench._

## Boundaries

### Covered by other PRDs

### Not planned
```

- **Problem:** the player's need, not a tool or the current software.
- **Failure behavior is required:** what the player sees when the game machine, a
  site or the server is down.
- **Acceptance criteria** have a number with a unit, or a yes/no check. No words
  such as "fast", "reliable" or "should". Never renumber an ID. Tests name the
  ID that they check.
- **Not planned** stops agents from building the obvious next feature.
- **No design:** no paths, formats, libraries or protocols. Link the ADR.

## ADR

One decision, about one page. Frontmatter: `status`, `date`. Sections: Context, Decision,
Alternatives considered, Consequences.

- **Write one for** a decision that is expensive to reverse, a contract (path,
  format, API, process), a dependency, or a good alternative that we reject.
  Not for implementation details.
- **Evergreen:** principles and strategy only. No open questions, progress,
  measurements or facts about today's setup.
- **Status:** `proposed` → `accepted` → `superseded` or `deprecated`. A superseded one also has
  `superseded_by: NNNN-<slug>.md`. Edit a proposed ADR freely. Change only the status of an accepted
  one. Never delete one.
- **A superseded ADR keeps only its frontmatter, its title and a link to the new one,** so that a search finds no old
  decisions. The new one says again what still holds. The old text is in the history of the file.
- **If a new ADR replaces only a part of an accepted one,** cut that part from the old one, and put a link to the new one in its place. This is the
  only change to its text.
- A change that contradicts an accepted ADR needs a new ADR and the maintainer's
  approval first.

## Domain model

- One page that shows the model as it is now: a map, and a diagram and a table for each
  subdomain. Change it in the same commit as the code or ADR that changes the model.
- Reasons go in an ADR. A new field needs no ADR. A new subdomain, or an entity that breaks a
  rule of [ADR-0019](adr/0019-domain-model.md), does.

## Research

- **One file per subject:** a product, site, technology or ecosystem, such as
  `prowlarr.md` or `arr-stack.md`. Never a topic, such as "discovery". Compare
  subjects in the ADR that uses the research.
- A large subject can have several files, `<subject>-<part>.md`, with `<subject>.md` as the
  overview. A part is a part of the subject, such as `deadsync-profiles.md`, not one of our
  features.
- Extend the file of a subject that has one. Say what was not checked.
- Frontmatter: `date` and `sources`. Name the version or commit, and a method that others can repeat.
- Do not change old findings. Add a section with a new date.

## Plan

- Frontmatter: `status` (`draft`, `active`, `done` or `dropped`), `done` with the date when it has ended, and `design`.
- Sections: Goal, Scope, Steps, Open questions, Done when, Progress log.
- When a question is answered, write the answer in its PRD or ADR, remove the
  question, and add a line to the progress log.
