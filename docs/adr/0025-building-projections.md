# ADR-0025: Refreshing libraries and building projections

## Status

Proposed

## Date

2026-12-28

## Context

- The index says what is in the folders of the user ([ADR-0021](0021-database-model.md)). The user, the game
  and sync tools change these folders at any time.
- A projection is **defined** by a filter and a sync ([ADR-0004](0004-packs-and-projections.md)). It is **built** as a
  folder with thousands of links and corrected simfiles.
- To build takes time, and can stop in the middle: the disk is full, a folder is gone, the server
  restarts. Meanwhile, hearts, lists and the catalog change.
- Other tools have the same task. Terraform compares what is written with what is there, and does the
  difference. Kubernetes does so all the time. Google has rules for the API of such resources
  ([AIP-128](https://google.aip.dev/128)).

## Decision

**A user says what a projection must be. Grooverr compares that with the folder, and does the difference,
again and again, until they are the same.**

```
filter + sync  --->  what must be there  ---+
                                            +--->  difference  --->  one song at a time
folder on disk --->  what is there       ---+
```

A library works in the same way, one step before: the folders of the user say what must be in the index.

```
folders of the user  --- refresh --->  index  --- filter + sync --->  projection  --- file sync --->  game
     Library: RefreshLibrary                    Projection: RefreshProjection          not grooverr
```

### Refreshing a library

- **A refresh looks through all libraries,** and reads a song only if its files have another size or time than before.
  Without changes, that takes less than a second on a local disk. So there is no list of what changed.
- **It starts by itself:**
  1. at the start of the server;
  2. when a file changes, once the folder has been quiet for 10 s, so that a pack is copied to the end first;
  3. once a day, in the night, because a network disk often does not report changes.
- **Courses, playlists and profiles** are looked through every 30 s. They are small, and a heart from the game must
  show soon.
- **A folder that is gone, or empty but had songs before, is a problem and not a change.** Its songs stay in
  the index as they were, and the library is `FAILED`. The other libraries are read.
- When it is done, each projection compares again.

### Building a projection

- **It starts** at the start of the server, after a refresh of a library, and when a filter, sync, heart, list or score
  changes. Changes that come close together are done in one go.
- **It always compares again.** There is no list of steps to remember. So to resume after a restart, to try
  again after an error, and to follow a new change are all the same thing: compare, and do the difference.
- **The folder is the truth** about what is there. The index of it can be built again
  ([ADR-0021](0021-database-model.md)). The database keeps only what the user asked for, and the state.
- **One song at a time, complete or not at all.** A song is built in a hidden folder in `projections/` and
  renamed into place. So a game or a sync tool never sees half a song, and a stop costs one song at most.
- **The files of a pack that are not songs** are compared in the same way, and come first.
- **One bad song does not stop the others.** It is tried again at the end.
- **The projection with the fewest songs to do comes first.** So a heart does not wait for a new projection with 10,000 songs.
- **While something cannot be read that a filter can ask for,** such as the folder of the players, one score or a course with a mistake, no song leaves a projection.
- **What grooverr does not know stays:** a simfile without an original, and hidden files, such as the mark of a sync tool.
- **One at a time for each projection.** A change of the filter in the middle of the work counts from the next song.
- **The rules that protect songs** ([ADR-0004](0004-packs-and-projections.md#when-a-projection-does-not-follow-its-filter))
  are checked when the difference is made, before anything is removed.

### The state

A library and a projection are resources with a state (AEP-216), and the names are those of the standard. This is a
projection. A library is the same, without `DELETING`:

```mermaid
stateDiagram-v2
  direction LR
  [*] --> CREATING: CreateProjection
  CREATING --> ACTIVE: all songs are there
  ACTIVE --> UPDATING: RefreshProjection or change
  UPDATING --> ACTIVE: all songs are there
  CREATING --> FAILED: tries used up
  UPDATING --> FAILED: tries used up
  FAILED --> UPDATING: RefreshProjection or change
  ACTIVE --> DELETING: DeleteProjection
  DELETING --> [*]: folder is gone
```

DeleteProjection works in every state.

| State      | What a client does with it                                                 |
| ---------- | -------------------------------------------------------------------------- |
| `CREATING` | Tells the user to wait before the game gets the folder                     |
| `ACTIVE`   | Nothing                                                                    |
| `UPDATING` | Shows how many songs are left, from `pending_song_count`                   |
| `FAILED`   | Shows `problems`, and what a person must correct. It is a health issue too |
| `DELETING` | Waits until it is gone                                                     |

- **Create, update and delete answer at once.** They check the request and save what is asked. A wrong
  filter is an error of the call. What goes wrong later is in the projection.
- **`problems` have reasons of their own,** apart from errors of calls ([ADR-0013](0013-api.md#errors-and-problems)).
- **Errors that can pass** are tried again after 1 s, and then after longer and longer times, for about
  5 minutes. After that, and at once if only a person can help, such as when a playlist in the filter is
  gone, the projection is `FAILED`.
- A delete that fails also becomes `FAILED`, and goes on after RefreshProjection or the next refresh of a library. The projection does not come back.
- **RefreshProjection starts the work at once**, as a refresh of a library in Jellyfin. It is the same compare, so
  it can be called at any time, and changes nothing if all is right. A user needs it after a correction, such
  as a full disk, or after a change by hand in the folder.
- RefreshLibrary does the same for the index of a library, and the projections follow. Both answer at once and show their
  progress.
- **To see the difference before it is done** is a search ([schema](../../proto/grooverr/v1/projection.proto)),
  and needs no plan of its own.

## Alternatives considered

### Do the work inside the call

- No states. But a call would take minutes, and a change of a heart in the game has no call at all.

### A scan as a resource, with a start and an end

- It is an operation with another name. It says what was done, and not if the catalog is right.

### `Operation` of AEP-151

- The standard for one long call. But the work also starts with no call, and has no end: the projection must stay
  right. The state of the projection says all that an operation would.

### Only a flag that says work is going on, as `reconciling` in AIP-128

- One field less, but a client could not see that the projection is new, or that a person must help.

### A queue of steps, saved in the database

- It can resume at the exact step. But the steps are out of date as soon as a list or folder changes, and
  the saved queue can be wrong. To compare again is always right.

### Terraform's way: show a plan, and wait for approval

- Safer for a large change. But each heart would need an approval. Nothing is lost by a change of a projection,
  because the originals stay.

## Consequences

- All of a projection must be compared after each change. The index makes this one query.
- After a change by hand in a projection, RefreshProjection or the next refresh of a library puts back what grooverr had made. A song that was put there
  by hand has no original, so it stays, and is a problem to look at.
- The game can read a projection while songs come and go. The user sees some of them until the next reload.
- Tests stop the work at every step, and check that the next run ends with the right folder.
