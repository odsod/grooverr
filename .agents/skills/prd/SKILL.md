---
name: prd
description: "Write or update a PRD in docs/prd/: the player-facing behavior of one grooverr capability, with measurable acceptance criteria. Use when the user asks for a PRD, a feature spec, user-facing behavior or acceptance criteria, or when a change alters what a player sees or does. Not for software design: that goes in an ADR (docs/adr/)."
---

# PRD

|            | PRD                                         | ADR                                        |
| ---------- | ------------------------------------------- | ------------------------------------------ |
| Answers    | What does a player do, see and get? Why?    | How is it built? Why this design?          |
| Lifetime   | Living: edit in place when behavior changes | Fixed: superseded by a new ADR, not edited |
| Path       | `docs/prd/<capability>.md`                  | `docs/adr/NNNN-<slug>.md`                  |
| Checked by | Acceptance criteria, as tests               | Code review                                |

**The test:** can a player observe it without reading code or state files?
Yes: PRD. No: ADR. The player sees a playlist in the game, so its content and
order are PRD. Its file format is a contract, so it is ADR.

## Scope

- One PRD per capability in the "Capabilities" table of
  [ADR-0002](../../../docs/adr/0002-high-level-architecture.md). Two small
  capabilities can share one PRD. Say so in its title.
- File name: the capability in lowercase kebab case, such as `players.md`. No
  number.
- Use the terms of ADR-0002: pack, song, chart, original, view, player,
  profile, source.

## Process

1. Read ADR-0002, the ADRs that touch the capability, and the existing PRDs.
2. Draft from the conversation and the ADRs. Do not interview the maintainer
   first.
3. Put each gap in "Open questions" of the active plan (`docs/plans/`), never
   in the PRD. Ask the maintainer only what blocks an acceptance criterion.
4. The maintainer reviews. Status goes from `Draft` to `Accepted` when the plan
   has no open question about it.
5. A change in behavior edits the PRD in the same commit as the code and the
   tests.

## Template

```markdown
# PRD: <Capability>

- Status: Draft | Accepted
- Updated: YYYY-MM-DD
- Design: [ADR-NNNN](../adr/NNNN-<slug>.md), …

## Problem

- 2 to 4 bullets: what a player needs, and why it matters to them.

## Behavior

- <Trigger> → <what the player sees, hears or gets>.
- …

### When something fails

- <Failure> → <what the player sees, and what still works>.

## Acceptance criteria

1. **AC-1** <Observable, measurable statement>. _Check: system test |
   manual | bench._
2. …

## Boundaries

### Covered by other PRDs

- <Topic a reader might expect here> → the `<capability>` PRD.

### Not planned

- <What the whole product will not do>. <The ADR or maintainer decision behind
  it.>
```

## Rules

- **Stay grounded.** Each statement must trace to an ADR, the maintainer's words or
  measured data. Check it against the decided design. Put anything unknown in
  the plan, never in a confident sentence.
- **The problem is the player's need, not a tool.** Describe it at the level
  of the player's life: to dance, to find good songs, to play together.
  Never describe the current implementation, an old tool or a
  workaround. Those change; the need does not.
- **Short.** About 120 lines. A longer PRD covers two capabilities: split
  it.
- **Behavior lines are cause and effect:** a trigger, then an observable
  result. Cover timing, feedback and failure. Failure behavior is required:
  the player must know what they see when the game machine, a source or the server
  is down.
- **Acceptance criteria are measurable.** Each one has a number with a unit
  or a yes/no check, and says how it is checked.
  - Banned words: fast, quickly, seamless, intuitive, reliable, robust,
    user-friendly, should, appropriate.
  - A number that needs data: write the target and add "(target; bench
    confirms)".
  - Say which numbers are proposals. A number is grounded only if it comes
    from an ADR, the maintainer, or a calculation shown in the PRD.
  - IDs are stable. Never renumber. A dropped criterion stays as
    `**AC-n** Removed: <reason>.`
  - Tests name the criterion they check, such as `test_players_ac3_...`
    or a docstring `PRD players AC-3`.
- **No design.** No file paths, code, libraries, protocols, file formats or
  component internals. Link the ADR instead.
- **Boundaries are required, in two kinds.** They stop agents from building
  the obvious next feature.
  - "Covered by other PRDs": the topic belongs to the product, in another
    PRD.
  - "Not planned": the whole product will not do it. Each item names the ADR
    or the maintainer decision behind it. An undecided item goes in the plan.
- **Style:** ASD-STE100 Simplified Technical English. Short sentences, active
  voice, plain verbs. Bullets over prose. No em dashes.

## Done when

- Every template heading is present. Each open question in the plan names the
  criterion or boundary item it blocks.
- Every criterion has an ID, a measure and a check method.
- No sentence describes design. Each design reference is an ADR link.
