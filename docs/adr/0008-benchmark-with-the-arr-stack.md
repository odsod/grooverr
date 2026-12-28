# ADR-0008: Benchmark with the arr stack

## Status

Proposed

## Date

2026-12-28

## Context

- The arr stack solves the same problem for other media: find it, get it,
  organize it and use it. Here the term covers Sonarr, Radarr, Lidarr, Prowlarr
  and Seerr, with Jellyfin for use.
- Many self-hosters already run these apps. They know the terms, the setup and
  the behavior.
- These apps have met problems that we have not met yet.

## Decision

Before we design a feature, look at how the arr stack solves it. Use its
convention unless we have a reason not to.

| Area                                | Look first at  |
| ----------------------------------- | -------------- |
| Library, import, hardlinks          | Sonarr, Lidarr |
| Sources and search                  | Prowlarr       |
| Requests and approval               | Seerr          |
| Browsing, players, use              | Jellyfin       |
| API, keys, settings, events, health | Sonarr         |
| Container, volumes, users, upgrades | All of them    |

- **Record the comparison.** The ADR for a feature names the convention, and says
  if we follow it. If we do not, it gives the reason.
- **Games decide formats, the arr stack decides server conventions.** For songs
  and player data, [ADR-0003](0003-upstream-formats-first.md) wins.
- **One app.** We take ideas from several apps, not their split into several
  services ([ADR-0002](0002-high-level-architecture.md)).
- **Benchmark, not a checklist.** A feature is not needed only because an arr app
  has it.
- **Study behavior and documentation.** Before any code is copied, check that its
  license fits ours.

## Alternatives considered

### Design each feature from zero

- We would repeat known mistakes, and users would learn new terms for known
  things.

### Copy the arr stack as it is

- Its model is a known work that is searched for by title and quality. Simfiles
  come as packs, with no central database of works and no quality levels.

### Fork an arr app

- The media model reaches through the whole app, and we could not use DeadSync's
  crates directly ([ADR-0007](0007-rust-and-deadsync-crates.md)).

## Consequences

- A self-hoster can guess how grooverr works.
- Each feature costs a short study first. The results go in
  [`docs/research/`](../research/).
