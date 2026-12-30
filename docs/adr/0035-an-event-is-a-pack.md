---
status: superseded
superseded_by: 0038-events.md
date: 2026-12-29
---

# ADR-0035: An event is a pack

## Context

- [ADR-0030](0030-rankings.md) has a ranking for the charts of ITL Online, from the site of the event. Each event has a site of its own, and a new one each
  year. Some need a login.
- A player who wants to play an event needs its packs. StepManiaOnline has those of ITL Online and Stamina RPG for each year, with their unlocks.
- Only the event used entries that are charts. They brought a type, five fields and links by hash.

## Decision

- **An event is a pack.** A search finds it, as any other pack. No event has an indexer.
- **A ranking is of packs, songs or step artists.** It has no entries that are charts. This replaces what ADR-0030 says about events and charts. All else in it stays.
- **A site becomes an indexer if it has packs or songs to get, or says what is popular or good,** and is there for more than one event.

## Alternatives considered

### An indexer for each event

- New code each year, for one list that ends with the event. The points of a chart are the only thing that the pack does not have.

### One indexer for all years of ITL Online

- The site of 2026 has another form than that of 2025, and needs a login.

## Consequences

- Grooverr does not say how many points a chart has in an event. The site of the event does.
- A site that ranks charts by their hash needs the type again, and a new ADR.
