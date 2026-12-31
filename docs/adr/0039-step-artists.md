---
status: accepted
date: 2026-12-30
---

# ADR-0039: Step artists

## Context

- Players follow step artists: "what else is there by this person?" is a usual way to find a pack.
- [itgcontent.net](https://itgcontent.net) ranks step artists, but does not say which packs are theirs. Other sites name the authors of a pack or of its charts.
- Nothing identifies a step artist but the name, and the credits in simfiles are free text ([research](../research/step-artist.md)): several people in one credit, a
  technique, or a rating.

## Decision

### A step artist is a resource

- **`step-artists/{id}`** has a name, and is joined by the rules of [ADR-0037](0037-one-catalogue.md#one-way-to-join). It has no facts about the person.
- **`known_aliases` has the other names:** how other sites write it, and those that our short list of corrections joins, such as `DVogan` for `D.Vogan`. A search
  finds them, and a credit with one links to the step artist.
- **A publication, a line of a ranking and the steps of a chart say their `step_artists`.** So the same filter finds the packs in Discover and the charts in the library.
- Discover shows the step artists in the order of a ranking. Each opens to their packs.

### Who is one

- **Only a site makes a step artist:** one that ranks them, or that names the authors of a pack. For now these are itgcontent.net, ITGdb and the index of the
  [spreadsheet](../research/itg-packs-sheet.md).
- **A credit in a simfile only links to one that is there.** It never makes one, because many credits are no person.
- Words for nobody in particular, such as "Various", are left out.

### A credit with several people

- It is split at signs such as `&`, `+` and `,` **only if each part is a step artist that is there.** Else it is one name.
- **The text of the file stays as it is,** in the API and on the page. `has_step_artist("name")` still looks in the text, and finds those that no site names.

### Which packs are theirs

- **Those where a site names them as an author, or where more than half of the songs are theirs.** The packs with fewer of their songs come after, as "also in".
- When somebody opens a step artist, Grooverr asks StepManiaOnline for the credit, and saves the answer.
- That search finds parts of names too, and does not say which credit it found. So for a short name, "also in" can be wrong.

### What this replaces

- [ADR-0022](0022-api-schema.md) had no resource for step artists, because nobody had a list of them. Now some sites do.

## Alternatives considered

### Only a name in the filter

- No new resource. But a table of step artists, and a link from a pack to its author, need one ID for all spellings.

### Each credit makes a step artist

- Nobody is missed. But then thousands of texts that are no person are in the list.

### Aliases that people edit

- Each server would have its own list, and all would do the same work. The list of corrections in the repo is for all, and grows by pull requests.

## Consequences

- Two people with one name are one step artist.
- One person with two really different names is two, until the list of corrections joins them.
- A step artist that no site names is found only by text.
- When a site that names somebody is turned off, and no other does, the step artist is gone. The credits stay.
