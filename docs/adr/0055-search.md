---
status: accepted
date: 2027-01-02
---

# ADR-0055: One rule for all searches

## Context

- People write a name in many ways: `jpop`, `j-pop` and `j pop`. Each found something else.
- Songs had the full-text search of SQLite, other lists had a function of ours, and the page looked for packs by itself. The same words found different things in each place.
- For one kind of music, an agent needed one call for each of its names.
- [What SQLite can do, and what we measured](../research/sqlite-search.md).

## Decision

**All searches in what Grooverr has follow one rule, in one module: [`search.rs`](../../crates/grooverr-core/src/search.rs).**

- **Capitals, accents and signs do not count.** `J-Pop` is the words `j` and `pop`.
- **Each two and three neighbors are one word too,** in the text and in the question. So `hard core`, `hard-core` and `hardcore` find the same.
- **All words must be there, and only the last can be unfinished.** So a search while typing works, and `j pop` does not find each `j...` with each `pop...`.
- **What fits best comes first:** the same name, then names with all words, then names where the last one is unfinished, then those that have the words elsewhere, such as in the artist.
  After that, and with an `order_by`, the list has its usual order.
- **`search()` can stand anywhere in a filter.** `search("eurobeat") || search("j-pop")` finds what has one of them, and the order is that of the first.
- **A search that asks the sites is there only once,** and not inside `||` or `!`: in ListReleases, ListPublicationSongs and ListSiteProfiles. Each site has its own rule.
- **Songs and charts use FTS5 of SQLite,** with `unicode61` and the text of our rule. The short lists read each name with the same rule.
- **The page asks the server for packs too,** and has no rule of its own. A pack is also found by the name of its series.
- **The genre of the simfile is searched, but is no filter.** Few songs have one, and it is free text.

## Alternatives considered

### Trigrams

- FTS5 can find any part of a word. But it finds nothing for `dj`, and it finds `art` in `heart`.

### A tokenizer of our own

- SQLite can take several spellings for one word. That needs C functions, and we have no `unsafe` code.

### The order of FTS5

- `bm25()` counts how often and where words are. It works only for lists with FTS5, and nobody can say why one song is before another. For names, "the same name first" is enough.

### Another search engine

- Tantivy and the like are one more index to keep right, for a few thousand names.

## Consequences

- `dan rev` does not find "Dance Dance Revolution" any more, and `dance dance rev` does.
- A wrong letter finds nothing, and no list says that `dnb` is "drum & bass".
- `D.D.R` is found by `ddr`, but a name with four or more parts only by its parts.
- The index of the text is about three times as large, which is some megabytes.
