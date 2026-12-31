---
status: accepted
date: 2026-12-31
---

# ADR-0042: The number of a site has its name

## Context

- Some sites say what is good: how often people play a pack, how popular it is, or how much they like a step artist. Most of them have no files.
- [ADR-0030](0030-rankings.md) gave all of this one general form, a ranking with entries. A client had to read a description to know what `score` meant, and had to join two
  resources to show one pack.
- Those lists share little. Each number has its own meaning, and only one site can say it.

## Decision

### A field for each number

- **A number that only one site measures is a field with the name of the site,** on the thing that it is about: `Publication.arrowcloud_popularity`,
  `Publication.etterna_online_play_count`, `StepArtist.itgcontent_score`.
- **Grooverr passes it on as it is.** It never makes one number out of two sites, and never compares them.
- **A field is not set if the site is off, was not read yet, or does not know.** Zero is a number that the site said.
- **A sum of ours over the counts of one site has the name of that site too,** such as `StepArtist.arrowcloud_weekly_play_count`. The comment of the field says what is added up.
- **What several sites say about the same thing stays one field without a name of a site:** the name, the date, the levels and the number of songs
  ([ADR-0037](0037-one-catalogue.md#three-kinds-of-facts)).
- **Lists filter and sort by these fields** as by all others. There is no other form for a top list.

### A site gives all that it knows in one list

- **The full list of a site has its releases, its packs and its step artists.** A site without files has a list without releases.
- **What a site says of a pack is a `Publication` with only the fields that it knows,** and so for a step artist. The join copies them without a rule for each site.
- The joined pack keeps its ID at each site, so that its charts and plays are found by the ID, and not by its name.
- A pack that a site only counts, and that nobody offers, is not in the catalogue.

### What still holds from ADR-0030

- **A site is an indexer, also without files.** On and off, the state and the wait after a failure are the same.
- **Nothing is downloaded because of a number,** as in [ADR-0009](0009-indexers.md).
- **No filter of the songs or charts of the library knows these numbers.** A person or an agent puts songs on a playlist.

### No data about players

- **Grooverr does not save names or scores of players on these sites,** and no field can hold them. It asks for no leaderboard.
- Lists of plays: see [ADR-0037](0037-one-catalogue.md#plays-of-a-chart).
- Step artists are credited in the files that they publish, so their names stay.
- Grooverr does not take the API key of a player: the key can send scores in their name, and the file with it is
  never opened ([ADR-0005](0005-player-data.md)).

## Alternatives considered

### Rankings with entries

- A new list needs no change of the schema. But a client must know each list anyway to say what its number means, and the general form had fields for three kinds of things.

### General fields, such as `popularity`

- Shorter names. But then Grooverr decides whose number it is, and it changes its meaning when an Admin turns a site off.

### A map from the site to its numbers

- No new field for a new site. But the schema could not say what a number is, and a filter could not check its name.

## Consequences

- A new number needs a change of the schema, of its reader, and of the page.
- The place in the list of a site is not there. The order by the number gives it.
- A list of a site that has no number, such as a random choice of songs, has no place in Grooverr.
