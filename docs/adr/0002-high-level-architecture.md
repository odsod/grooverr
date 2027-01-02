---
status: accepted
date: 2026-12-28
---

# ADR-0002: High-level architecture

## Context

### Goals

- **One server** for discovery, curation and use of simfiles. For video this
  takes several apps: Prowlarr, Sonarr, Seerr and Jellyfin.
- **People and agents are equal.** The web page and agents use the same API.
- **Works for others.** It depends on standards, not on one private setup, so
  it can become open source and run in a container beside the arr apps.
- **Small scope.** Existing tools do what they already do well.

### Forces

- State that is spread over many files, and tied to one machine or folder
  layout, is hard to change and impossible to share.
- DeadSync is the most active engine for these games. It is written in Rust, and
  its parsing crates work outside the game
  ([research](../research/deadsync.md)).
- DeadSync has no remote API. It reads files, so files are the interface.

## Decision

```
  sites             Grooverr                       game
 (websites)   ->  API + web page         files     DeadSync
                  packs,               <-------->  reads songs and profiles,
                  player data          file sync   writes scores and favorites
```

### Terms

| Term         | Meaning                                                                                                      |
| ------------ | ------------------------------------------------------------------------------------------------------------ |
| **pack**     | A folder of songs, as its maker published it                                                                 |
| **song**     | One folder in a pack: a simfile, audio and images                                                            |
| **chart**    | Steps known by their hash. The same steps are one chart, in every copy                                       |
| **steps**    | A chart as one song has it: difficulty, level, credit, description, chart name, and notes timed to its music |
| **original** | A `Pack.ini` or simfile as it was before Grooverr changed it, kept in the pack                               |
| **library**  | All packs of all song folders on the server, which Grooverr and the games can both read                      |
| **player**   | A person who dances. Has favorites, playlists and scores                                                     |
| **user**     | A person or agent with a login or key, and a role                                                            |
| **profile**  | The folder in which DeadSync keeps one player's data                                                         |
| **release**  | A pack or song that a site offers, before it is in the library                                               |
| **site**     | A website that Grooverr can read, for packs, scores or facts. The arr apps call it an indexer                |

### Principles

1. **Upstream first.** Use the formats and names of the games
   ([ADR-0003](0003-upstream-formats-first.md)).
2. **Conventional server.** Benchmark with the arr stack before we invent our own
   solution ([ADR-0008](0008-benchmark-with-the-arr-stack.md)).
3. **One home for each fact.** If upstream has a format for it, a file in that
   format is the truth. The database holds only the rest, and an index that can
   be built again.
4. **Files are the interface to the game.** Grooverr manages normal folders. It
   does not talk to the game ([ADR-0006](0006-file-sync-is-external.md)).
5. **The API comes first.** The web page has no private way in.
6. **Files are safe.** Grooverr changes a pack only when a user asks for it, and keeps the original
   ([ADR-0004](0004-original-files.md)).
7. **Be a good guest.** The sites are run by volunteers. Download only when a
   person or an agent asks for it.
8. **Keep it simple.** Choose the solution that gives most of the value for little of the
   work. Add the rest only when a real need shows.
9. **Predictable before complete.** Each thing follows one simple rule, the same everywhere, that fits in one
   sentence. A rare case gets no rule of its own. It can have a poor result, but never a surprising one:
   - **Nothing is lost in silence:** no file, and nothing that a person did.
   - **Grooverr says what it sees,** and does not guess why.
   - **It can be put right,** by a person or by the next look at the files.

   If the simple rule does all three in a rare case, leave it. If not, change the rule for all, and add no exception.

### Capabilities

| Capability | What it does                          |
| ---------- | ------------------------------------- |
| Library    | Keep packs in order, and correct them |
| Players    | Favorites, playlists and scores       |
| Discovery  | Search sites and download             |
| Preview    | Hear a song and see its steps move    |

Each capability has one PRD in [`docs/prd/`](../prd/).

## Alternatives considered

### Plugins for Jellyfin and the arr apps

- Their data models are films, series and albums. A chart, a difficulty or a
  pack has no place in them.

### Build it into DeadSync

- The game already has in-game discovery ("Find Content"). A server is also
  needed when the game is off, for a phone, and for agents.

## Consequences

- A user must set up file sync or a mount.
- A change shows in the game at the next reload or start.
