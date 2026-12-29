---
status: accepted
date: 2026-12-28
---

# ADR-0014: Chart preview in the browser

## Context

- A player must see the steps move to the music to judge a chart. Numbers such as
  level and BPM do not show if the steps fit the song.
- The preview must agree with the game, in timing and in notes.
- It must work on a computer and on a phone, and for songs that are not downloaded.

## Decision

**The server reads the chart, and the browser only draws it.**

- The server parses the simfile with the game's own parser
  ([ADR-0007](0007-build-on-deadsync.md)). It sends each note with its time in
  seconds, its column and its type. Tempo changes and stops are already in the times.
- The browser plays the music and draws arrows on a canvas with our own small viewer.
  The clock of the audio decides the position, not a timer.
- The preview plays each song in its true sync, also if its files have ITG sync, so notes and music fit in the browser. If nobody
  knows the sync, it stays as published
  ([ADR-0010](0010-sync-correction.md)).
- The scroll speed is constant. Effects and backgrounds of the game are not drawn.

### Songs that are not in the library

- The server fetches the archive of that song, with all its files ([ADR-0009](0009-indexers.md)). Pictures are a small part of it, and a download
  then needs no other request. Each result of a search says if it has a preview.
- The archive goes into a cache with a size limit, not into `packs/`. The oldest goes first. A download uses the cache where it can.
- The answer comes when the music and the steps are both there.
- A preview is fetched only when somebody opens it, because a site can count it as a download. Lists never load previews ahead, and an agent
  chooses from the list first.

## Alternatives considered

### Embed SMEditor

- A good viewer that exists ([research](../research/smeditor.md)). It reads the simfile
  with its own parser, brings a whole editor, and the page cannot control it.

### Parse in the browser with `rssp` as WebAssembly

- The same parser, but a phone must load it, and the server has the result already.

### Use a browser game such as StepFever or Stepzone

- They are whole games with their own parsers ([StepFever](../research/stepfever.md),
  [Stepzone](../research/stepzone.md)).

### Make a video on the server

- Costs much computing for each chart, and speed or difficulty cannot change while it
  plays.

## Consequences

- An agent can read the same notes through the API and judge a chart too.
- We maintain a viewer, but no parser.
- The look is not exactly that of the game.
