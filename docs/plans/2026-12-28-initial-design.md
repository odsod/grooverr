# Plan: Initial design

- Status: Active
- Design: [ADR-0002](../adr/0002-high-level-architecture.md) and the ADRs and
  PRDs that it leads to

## Goal

- The maintainer has accepted the PRDs and ADRs that a first version needs.

## Scope

- **In:** discuss, research, and write PRDs and ADRs.
- **In:** the `.proto` files, because the schema is a design document.
- **Out:** all other code. No prototype until the maintainer says so.
- **Out:** migration from other tools.
- Commit straight to `main` during this plan.
- The domain model, database, API and pages are worked out together, in rounds. What one shows
  changes the others. Nothing is accepted before they fit.

## Steps

| Topic            | Documents                                                                                                                                                                   | State     |
| ---------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------- |
| Songs and packs  | [catalog](../prd/catalog.md), [ADR-0004](../adr/0004-packs-and-projections.md)                                                                                              | In review |
| Existing library | [existing-library](../prd/existing-library.md), [ADR-0024](../adr/0024-inside-or-outside-the-game.md)                                                                       | In review |
| Player data      | [players](../prd/players.md), [ADR-0005](../adr/0005-player-data.md)                                                                                                        | In review |
| Sync             | [ADR-0006](../adr/0006-file-sync-is-external.md)                                                                                                                            | In review |
| Upstream         | [ADR-0003](../adr/0003-upstream-formats-first.md), [ADR-0007](../adr/0007-build-on-deadsync.md)                                                                             | In review |
| Rust, code       | [ADR-0011](../adr/0011-rust.md), [ADR-0016](../adr/0016-code-structure.md), [ADR-0017](../adr/0017-feedback-loop.md)                                                        | In review |
| Arr stack        | [ADR-0008](../adr/0008-benchmark-with-the-arr-stack.md)                                                                                                                     | In review |
| Discovery        | [discovery](../prd/discovery.md), [ADR-0009](../adr/0009-indexers.md)                                                                                                       | In review |
| 9 ms sync        | [ADR-0010](../adr/0010-sync-correction.md)                                                                                                                                  | In review |
| Users, API       | [ADR-0012](../adr/0012-users-and-rights.md), [ADR-0013](../adr/0013-api.md)                                                                                                 | In review |
| Preview          | [preview](../prd/preview.md), [ADR-0014](../adr/0014-chart-preview.md)                                                                                                      | In review |
| Web page         | [ADR-0015](../adr/0015-web-stack.md)                                                                                                                                        | In review |
| Deployment       | [ADR-0018](../adr/0018-deployment.md)                                                                                                                                       | In review |
| Domain model     | [Domain model](../domain-model.md), [ADR-0019](../adr/0019-domain-model.md), [ADR-0020](../adr/0020-duplicates.md)                                                          | In review |
| Database model   | [ADR-0021](../adr/0021-database-model.md), [ADR-0026](../adr/0026-database-migrations.md)                                                                                   | In review |
| API schema       | [ADR-0013](../adr/0013-api.md), [ADR-0023](../adr/0023-protobuf-schema.md). [ADR-0022](../adr/0022-api-schema.md). The [schema](../../proto/grooverr/v1/) has all resources | Next      |
| Main tasks       | Each task first as the calls of an agent, then as a page that uses the same calls. Check both against the domain model and the database                                     | Next      |
| First version    | [The plan](2026-12-28-first-server.md), [ADR-0027](../adr/0027-from-call-to-answer.md), [ADR-0028](../adr/0028-background-work.md), [ADR-0029](../adr/0029-validation.md)   | In review |

## Open questions

### Catalog

- How does Grooverr know that a pack is for keyboard? The catalogue type is
  missing for many packs
  ([research](../research/stepmaniaonline.md#keyboard-packs)).

### Existing libraries

- How does DeadSync show a playlist whose songs are not in the game, such as `Hidden`?
- How long does a projection take to follow a filter, with a large library on a slow disk?
- Should Grooverr read profiles of ITGmania? DeadSync's import code could help. Without it, a user
  with only ITGmania gets the catalog and no player data.
- Both games run on Windows, and Grooverr does not. Is a container there good enough for a first try?
- The PRDs say "in the game". With only one projection that is what a player means. Which words does the page
  use with no projection, or with several?
- Does ITGmania prefer the projection if its own folder has the same song?

### Players

- How do we connect a course score to its course? The game uses a hash of the path on its own
  machine ([research](../research/deadsync-profiles.md#courses)).
- Is a favorite pack worth showing? DeadSync has them.
- What if one player uses two game machines?

### Sync

- Sync tools can put their own folders beside the profiles, such as `.stfolder`.
  Do they disturb DeadSync?
- What does Grooverr do with a conflict copy of `favorites.txt` that a sync tool
  made?
- Which tool does the setup guide use as its example? Proposal: Syncthing.

### Discovery

- Which indexers can give a preview? StepManiaOnline can, by reading parts of the zip.
  Zenius-I-vanisher shows links to single files, not tested. The others are not
  checked.
- Do all phones play Ogg Vorbis, or must the server convert some music?
- How do we know that two indexers have the same pack? Proposal: name and number of
  songs, then chart hashes after the download.
- Does "Download Pack" on Zenius-I-vanisher work without a login?
- When do we ask the owner of StepManiaOnline about the load?

### Users and API

- The check of names in JSON (unknown fields, and both forms of a name) and the filter on charts are designed but not tried in code.
- Can a user without a login see anything, for example on a screen at a party?

### Deployment

- Can one program file run on every Linux, also with DeadSync's crates and SQLite in it?
- How does an Admin who forgot the password get in? Proposal: a command of the program.
- The images on `ghcr.io` are private as long as the repo is. Until then, a server needs a
  login to pull them.
- Songs that a player installs in the game are not in Grooverr. What does it show for a
  favorite or a score of such a song?

### Project

- ITGmania. Proposal: it can read a projection, but favorites, playlists and scores
  work only with DeadSync at first.
- Is `grooverr` the final name?
- When does the repo become public?

### Research to do

- Jellyfin and Lidarr: users and libraries.
- ITGmania: where its formats differ from DeadSync's.
- ArrowCloud: which API paths give details about packs.

### Numbers to confirm

- Catalog AC-2: less than 1 MB of extra space per added song.
- Catalog AC-6: 10,000 songs ready within 60 s of the first start.
- Players AC-3: a removed favorite is gone within 60 s.
- Preview AC-2: arrows within 20 ms of the sound.
- ADR-0017: the time limits of the four commands, with DeadSync's crates included.
- Preview AC-3: a preview from the catalog starts within 1 s.

## Done when

- Every step above is accepted by the maintainer, and "Open questions" is empty or
  moved to a later plan.

## Progress log

Newest first.

- 2026-12-28: New: how a call is handled (ADR-0027), background work (ADR-0028), validation with real libraries (ADR-0029), and
  the [plan for the first server](2026-12-28-first-server.md). All files of a song go in a projection (ADR-0004).
- 2026-12-28: Read all ADRs and PRDs again and corrected what was out of date: types of our own, the role annotation as a
  rejected idea, a heart on a song and its copies, and subdomains in the table of resources.
- 2026-12-28: Each method says who can call it, with the option `access`, and one step before all methods checks it
  ([ADR-0012](../adr/0012-users-and-rights.md#who-can-call-a-method)). New `UserAccess` for the role and player of a user.
  Sessions moved below their user.
- 2026-12-28: Decided: how the database changes between versions, and the tools for it (ADR-0026).
- 2026-12-28: Decided: how the code uses the database: `db.read` and `db.write`, and SQL by hand in each resource (ADR-0021).
- 2026-12-28: Decided: one module for each service, with all about it. The code has no subdomains (ADR-0016).
- 2026-12-28: Decided: the generated types are the types of the program (ADR-0016).
- 2026-12-28: Renamed: a root folder is a `Library`, a source is an `Indexer`, and all songs together are the catalog
  (ADR-0022).
- 2026-12-28: Paths have no rules in the schema: the server checks them with the pattern of the resource. Tried in Rust
  (ADR-0013).
- 2026-12-28: ProjectionStats has the songs of a projection at each level (ADR-0022).
- 2026-12-28: A Problem has no songs: a projection says how many are left (ADR-0013).
- 2026-12-28: The values of a Problem are fields, and no longer a map (ADR-0013).
- 2026-12-28: A resource copies from another one only its name, and what its list can filter or sort by (ADR-0013).
- 2026-12-28: A resource with a `view` says which one it has, above the fields that depend on it (ADR-0013).
- 2026-12-28: Decided: a playlist is always `playlists/{id}`, with a field for its player (ADR-0022).
- 2026-12-28: Removed the library as a resource. State, progress and refresh are in each root folder (ADR-0022).
- 2026-12-28: Decided: a list of what users do, one for each call, and what it changed: the resource `Activity`. It says
  the user and the API key, so each agent or program has a key of its own
  ([ADR-0012](../adr/0012-users-and-rights.md#login-and-keys)).
- 2026-12-28: Decided: what can be updated has an `update_time`, from its files if it has some
  ([ADR-0013](../adr/0013-api.md)).
- 2026-12-28: Decided: a folder of songs for a game is a projection. It was called a view. In a list, `view` says how
  much of each resource comes, and replaces `read_mask` ([ADR-0013](../adr/0013-api.md)).
- 2026-12-28: Went through all fields again: what we know about valid values is a rule, also in answers. Tested with
  131,613 messages from a real library.
- 2026-12-28: Decided: what a source offers is a release, as in the arr stack. It was called a find.
- 2026-12-28: Decided: "steps" is a chart as one song has it, as upstream. A chart is known by its hash.
- 2026-12-28: Decided: conventions of the API that a machine can check are lint rules, in our own plugin for buf
  ([ADR-0023](../adr/0023-protobuf-schema.md#checks)). `state` and `problems` are standard fields, and each method
  that writes says which role it needs ([ADR-0013](../adr/0013-api.md)).
- 2026-12-28: Decided: a user can correct the name, series and year of a pack, for the projections
  ([ADR-0003](../adr/0003-upstream-formats-first.md)), and make and rename players
  ([ADR-0005](../adr/0005-player-data.md)).
- 2026-12-28: Decided: an agent can manage the library with the API, and what it cannot change has a reason
  ([ADR-0022](../adr/0022-api-schema.md#what-can-be-changed)). Added edits of courses, and DeleteSong.
- 2026-12-28: Decided: an error is about a call, and a problem is about a resource, with a list of reasons for
  each ([ADR-0013](../adr/0013-api.md#errors-and-problems)).
- 2026-12-28: Decided: a reference from a file to something that the library does not have is "unresolved", in
  the whole API ([ADR-0013](../adr/0013-api.md)).
- 2026-12-28: Decided: CEL is the only query language that we run. The rules in a course file are shown, and
  the schema says how to write them ([research](../research/crs.md)).
- 2026-12-28: Decided: a chart has counts of crossovers, footswitches, sideswitches, jacks, brackets and
  doublesteps, from `rssp` ([research](../research/deadsync-code.md#crossovers-and-other-counts-of-technique)).
- 2026-12-28: Decided: a chart is known by its content, as `charts/{hash}`, and can be in many songs. A song
  stays a folder in one pack ([ADR-0022](../adr/0022-api-schema.md#songs-and-charts)).
- 2026-12-28: The schema now has all resources: Source, Find, Download, User, Key, Session and Health are
  new. There is no Settings, because nothing was left to set. The role `Edit` is now `Editor`. Songs have
  their `pack`, and hearts a name ([ADR-0022](../adr/0022-api-schema.md)).
- 2026-12-28: Decided: the library is a resource with a state, in place of a scan. It is refreshed at the start,
  on a change and once a day ([ADR-0025](../adr/0025-building-projections.md#refreshing-a-library)).
- 2026-12-28: Decided: a projection is a resource with a state, and Grooverr compares and corrects its folder until
  it is as asked ([ADR-0025](../adr/0025-building-projections.md)).
- 2026-12-28: Decided: a filter defines a projection, and a playlist is the way to choose by hand
  ([ADR-0004](../adr/0004-packs-and-projections.md)). A chart is a resource
  ([ADR-0022](../adr/0022-api-schema.md#songs-and-charts)).
- 2026-12-28: Decided: no modes for a library inside a game or on a server, and `projections/` is the
  parent of all projections ([ADR-0024](../adr/0024-inside-or-outside-the-game.md)).
- 2026-12-28: Decided: Grooverr works beside an existing library, and a projection is optional
  ([PRD](../prd/existing-library.md), [ADR-0024](../adr/0024-inside-or-outside-the-game.md)).
- 2026-12-28: Decided: rules in the schema with [protovalidate](../research/protovalidate.md).
- 2026-12-28: Wrote down the principles of the API. By them, a song lists also the charts that DeadSync
  cannot play.
- 2026-12-28: Decided: one top type for each file, and nested types directly below their field.
- 2026-12-28: Decided: `StepsType` is an enum with all types of upstream
  ([research](../research/steps-type.md)), enum values have no
  prefix, and `UNSPECIFIED` is never used.
- 2026-12-28: Decided: resources have an order and refer only to those before them.
- 2026-12-28: Decided: standard fields come first in each message.
- 2026-12-28: Decided: `force` to delete what has other resources in it, and a full description at
  each filter.
- 2026-12-28: Decided: standard fields such as `display_name`, and links named after their resource.
- 2026-12-28: Decided: IDs are readable, from the name and a short hash.
- 2026-12-28: Decided: one service for each resource.
- 2026-12-28: Decided: single methods with batch methods beside them, all or nothing. No trial run
  (`dry_run`). Errors have a reason and all that a client needs to try again.
- 2026-12-28: Mapped the domain model to resources (ADR-0022), and wrote the schema of Library and
  Players again after it. Copied the AEPs into `docs/aep`.
- 2026-12-28: Wrote the schema of Library and Players, with `mise run check` for it.
- 2026-12-28: Decided: generated code is in git.
- 2026-12-28: Wrote ADR-0023 and new API conventions in ADR-0013: AEP, protobuf, buf and Connect.
- 2026-12-28: Tested protobuf, buf and Connect with Rust. Direction: use them, with AEP.
- 2026-12-28: Compared API standards and tested AEP with Rust.
- 2026-12-28: Tasks drive the design: first as calls of an agent, then as a page.
- 2026-12-28: Added series to the domain model.
- 2026-12-28: Decided: a suggestion is a playlist, and trusted agents can download without
  approval. Removed changes, suggestions and rejections from the model, and the suggestions PRD.
  Four subdomains are left.
- 2026-12-28: Changes stay in scope, but are decided after a check of pages, API and database.
- 2026-12-28: Decided: no undo. The opposite change takes the songs of an earlier one.
- 2026-12-28: Moved the diagrams and entities from ADR-0019 to a page that changes with the
  model.
- 2026-12-28: Compared the domain model with other games and Lidarr. Decided: the model covers
  all that the upstream formats can say. Added courses, hearts on packs and series, and
  playlists for everybody.
- 2026-12-28: Decided: no notes on songs, and no limits or other text for a player.
- 2026-12-28: Ordered the domain model in ADR-0019 into five subdomains.
- 2026-12-28: Wrote ADR-0022. Decided, to keep it simple: no measuring of sync, three
  sources to start with, and clients ask again for live data.
- 2026-12-28: Changed ADR-0021 to one database file. New principle: keep it simple, and
  choose the 80/20 solution.
- 2026-12-28: Wrote ADR-0021. Decided: two database files, one that can be built again and
  one to back up. Split the DeadSync research into parts.
- 2026-12-28: Moved duplicates from ADR-0019 to their own ADR-0020.
- 2026-12-28: Decided: the game shows every copy of a song, and the copies share hearts and
  scores.
- 2026-12-28: Counted [duplicates](../research/chart-hash.md) and wrote ADR-0019. Decided:
  every action on songs and lists is a change, in a simple form, and a heart counts for
  every copy of a chart.
- 2026-12-28: Decided: the domain model, the database model and the API schema come before
  any plan to implement.
- 2026-12-28: Decided: the default port is 9481, made from the name.
- 2026-12-28: Studied deployment of Jellyfin, Sonarr, Seerr and the LinuxServer.io images,
  and wrote ADR-0018. Decided: scheduled backups are out of scope, the container is the
  default, systemd works too, and GitHub Actions builds images and program files.
- 2026-12-28: Studied crates.io, Microsoft's Rust guidelines and the agent rules of four
  Rust projects. Wrote ADR-0016 and ADR-0017, and rewrote ADR-0011. Decided: four crates,
  and a feedback loop made for agents.
- 2026-12-28: Decided: a heart adds a library song to the game for every role, and a key
  can edit the lists of its user's player.
- 2026-12-28: Studied how DeadSync is built, as input for the Rust standards.
- 2026-12-28: Checked all documents against each other, and fixed what did not agree.
- 2026-12-28: Wrote ADR-0015: React with TanStack Router, not Start.
- 2026-12-28: Wrote ADR-0014 and the preview PRD. Decided: scrolling steps are in the
  first version. The page is mostly for planning on a computer, and must also work
  on a phone.
- 2026-12-28: Wrote ADR-0012, ADR-0013 and the suggestions PRD. Decided: personal
  logins, and the same roles for people and agents.
- 2026-12-28: Studied [Seerr](../research/seerr.md).
- 2026-12-28: Split ADR-0007: DeadSync stays there, Rust is ADR-0011.
- 2026-12-28: Studied the [9 ms sync bias](../research/9ms-sync.md) and wrote
  ADR-0010.
- 2026-12-28: Wrote ADR-0009 and the discovery PRD. Decided: no wanted list.
- 2026-12-28: Studied Prowlarr, Sonarr and the sites that offer packs. See
  [research](../research/).
- 2026-12-28: Added ADR-0008: benchmark with the arr stack.
- 2026-12-28: One web search found no self-hosted server of this kind.
- 2026-12-28: Tested DeadSync's crates outside the game. Wrote ADR-0001 to
  ADR-0007 and the library and players PRDs as proposals.
