---
status: accepted
date: 2026-12-30
---

# ADR-0038: Events

## Context

- Players meet in events: for some time, people play the same packs and compare their scores. Most events have several packs, and some get more while they run.
- [ADR-0035](0035-an-event-is-a-pack.md) said that an event is a pack. So nobody sees which packs belong together, or what is on now.
- No site lists all events with their packs and dates. The [spreadsheet of the community](../research/itg-packs-sheet.md) lists most events, with dates that are often
  open. Each event has a site of its own, in its own form.

## Decision

**Grooverr shows which events there are, and which packs belong to them. What a chart is worth in an event, and who leads, is for the site of the event.**

### An event is a resource

- `events/{id}` has a name, dates, organizer, place and page.
- **A publication and a pack of the library say their `event`.** So the same filter finds the packs of an event in Discover and in the library.
- **An event is not a series.** "ITL Online" is a series over the years. "ITL Online 2026" is an event.
- **It has numbers of its packs:** how many there are, how many the library has, and their plays of this week.
- Nobody edits an event in Grooverr.

### Which events there are

1. **The spreadsheet is an indexer** ([ADR-0009](0009-indexers.md)), which gives events, tags and step artists. So it is read once a day, and an Admin can test it or turn it off, as any other site.
2. **A short list in this repo** adds what the spreadsheet lacks: an event, a date, or another name of its packs. An entry goes away when the spreadsheet has it.

- **The last good answer of the spreadsheet is in the database until a newer one replaces it,** as the full list of a site is. If the spreadsheet cannot be reached, or
  cannot be read because its form has changed, the events stay as they were.
- What a row says in `( )` after the name, such as `(Base pack only)`, is not a part of the name.
- Several rows with one name are one event, with the year and the dates of the latest.
- Our list is put on top each time, and is never saved with the answer. So a new answer does not remove it.

### Which packs belong to it

- **Those whose name begins with the name of the event,** as whole words: "Stamina RPG 1" does not have the packs of "Stamina RPG 10".
- If several events fit, the longest name wins. A row of the spreadsheet for a part of an event, such as its unlocks, is no event of its own.
- So a new pack of an event joins by itself, and a pack that is long in the library is found too.

### Dates

- **A date that is not known is not guessed.** An event with only a month or "Q3" has its year, and no date.
- An event without dates is past when its year is over. In its own year, its state is not known.
- An event is current if today is between its start and its end, or if our list says that it is still going on. Discover shows the current ones first, then the others by
  year.

### What still holds

From ADR-0035, which this replaces:

- No event has an indexer.
- A ranking is of packs, songs or step artists, and has no entries that are charts.

## Alternatives considered

### A reader for the site of each event

- It can give an exact list of packs, and what each chart is worth. But the names find the packs, the worth is not ours to show, and the code ends with the event.

### Only our own list

- Then each event waits for us. The community keeps its spreadsheet already.

### A copy of the spreadsheet in Grooverr

- Then the events are there at the first start, without the internet. But the spreadsheet names no licence, and this repo is public. It can come later, if its owners agree.

### Only the names of packs

- Many packs share the first words of their names and are no event. And a name has no dates.

### Series in place of events

- A series is what a person or a `Pack.ini` says, for the order in the game. It has no dates, and has packs of many years.

## Consequences

- A pack with another name than its event is missed until our list has that name.
- An event that is neither in the spreadsheet nor in our list is not there.
- A new Grooverr that has never reached the spreadsheet has only the events of our list.
