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
- **A publication and the steps of a chart say their `step_artists`.** So the same filter finds the packs in Discover and the charts in the library.
- **It has numbers of their packs:** how many there are, how many the library has, the plays of this week, the most frequent tags, and when the newest was published.
  Lists sort and filter by them, so a person can compare.
- **The plays are those of the packs, and not of the charts.** Sites rarely say who made a single chart. A pack by several people counts for each of them, and the
  comment of the field says so: [ADR-0042](0042-numbers-of-sites.md).
- **There is no number of charts or songs,** because it would be too low for nearly everybody, for the same reason.
- Discover shows the step artists whose packs people play most first. A row shows the number that decides its place, so nobody has to guess the order. The score of a site is an order to choose. Each opens to their packs.

### Who is one

- **Only a site makes a step artist:** one that ranks them, or that names the authors of a pack. For now these are itgcontent.net, ITGdb and the index of the
  [spreadsheet](../research/itg-packs-sheet.md).
- **A credit in a simfile only links to one that is there.** It never makes one, because many credits are no person.
- Words for nobody in particular, such as "Various", are left out.
- **The spreadsheet often repeats the name of the pack where the author belongs,** and then it names nobody. The other sites do not do this. So a person who gave a pack their own
  name needs one of those ([research](../research/step-artist.md)).

### A credit with several people

- It is split at signs such as `&`, `+` and `,` **only if each part is a step artist that is there.** Else it is one name.
- **The text of the file stays as it is,** in the API and on the page. `has_step_artist("name")` still looks in the text, and finds those that no site names.

### Which packs are theirs

- **Those where a site or the spreadsheet names them as an author.** The packs with only some of their songs come after, as "also in".
- When somebody opens a step artist, Grooverr asks StepManiaOnline for the credit, once for each known spelling, and saves the answer.
- **It asks for the whole credit.** The search for a part finds "Ele" in "Electro". So "also in" lacks the songs that somebody made together with others.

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
