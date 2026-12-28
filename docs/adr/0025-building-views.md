# ADR-0025: Building views

## Status

Proposed

## Date

2026-12-28

## Context

- A view is **defined** by a filter and a sync ([ADR-0004](0004-packs-and-views.md)). It is **built** as a
  folder with thousands of links and corrected simfiles.
- To build takes time, and can stop in the middle: the disk is full, a folder is gone, the server
  restarts. Meanwhile, hearts, lists and the library change.
- Other tools have the same task. Terraform compares what is written with what is there, and does the
  difference. Kubernetes does so all the time. Google has rules for the API of such resources
  ([AIP-128](https://google.aip.dev/128)).

## Decision

**A user says what a view must be. Grooverr compares that with the folder, and does the difference,
again and again, until they are the same.**

```
filter + sync  --->  what must be there  ---+
                                            +--->  difference  --->  one song at a time
folder on disk --->  what is there       ---+
```

### How it works

- **It starts** at the start of the server, after a scan, and when a filter, sync, heart, list or score
  changes. Changes that come close together are done in one go.
- **It always compares again.** There is no list of steps to remember. So to resume after a restart, to try
  again after an error, and to follow a new change are all the same thing: compare, and do the difference.
- **The folder is the truth** about what is there. The index of it can be built again
  ([ADR-0021](0021-database-model.md)). The database keeps only what the user asked for, and the state.
- **One song at a time, complete or not at all.** A song is built in a hidden folder in `views/` and
  renamed into place. So a game or a sync tool never sees half a song, and a stop costs one song at most.
- **One bad song does not stop the others.** It is tried again at the end.
- **One at a time for each view.** A change of the filter in the middle of the work counts from the next song.
- **The rules that protect songs** ([ADR-0004](0004-packs-and-views.md#when-a-view-does-not-follow-its-filter))
  are checked when the difference is made, before anything is removed.

### The state

A view is a resource with a state (AEP-216), and the names are those of the standard:

```mermaid
stateDiagram-v2
  direction LR
  [*] --> CREATING: CreateView
  CREATING --> ACTIVE: all songs are there
  ACTIVE --> UPDATING: RefreshView or change
  UPDATING --> ACTIVE: all songs are there
  CREATING --> FAILED: tries used up
  UPDATING --> FAILED: tries used up
  FAILED --> UPDATING: RefreshView, scan or change
  ACTIVE --> DELETING: DeleteView
  DELETING --> [*]: folder is gone
```

DeleteView works in every state.

| State      | What a client does with it                                            |
| ---------- | --------------------------------------------------------------------- |
| `CREATING` | Tells the user to wait before the game gets the folder                |
| `ACTIVE`   | Nothing                                                               |
| `UPDATING` | Shows how many songs are left, from `pending_song_count`              |
| `FAILED`   | Shows `problems`, and what a person must correct. `health` has it too |
| `DELETING` | Waits until it is gone                                                |

- **Create, update and delete answer at once.** They check the request and save what is asked. A wrong
  filter is an error of the call. What goes wrong later is in the view.
- **`problems` uses the same reasons as errors of calls** ([ADR-0013](0013-api.md)). So an agent recovers in
  the same way.
- **Errors that can pass** are tried again after 1 s, and then after longer and longer times, for about
  5 minutes. After that, and at once if only a person can help, such as when a playlist in the filter is
  gone, the view is `FAILED`.
- A delete that fails also becomes `FAILED`, and goes on after RefreshView or the next scan. The view does not come back.
- **RefreshView starts the work at once**, as a refresh of a library in Jellyfin. It is the same compare, so
  it can be called at any time, and changes nothing if all is right. A user needs it after a correction, such
  as a full disk, or after a change by hand in the folder.
- **StartScan reads the library, and RefreshView builds one view.** After a scan, all views follow by
  themselves. Both answer at once and show their progress.
- **To see the difference before it is done** is a search ([schema](../../proto/odsod/grooverr/v1/view.proto)),
  and needs no plan of its own.

## Alternatives considered

### Do the work inside the call

- No states. But a call would take minutes, and a change of a heart in the game has no call at all.

### `Operation` of AEP-151

- The standard for one long call. But the work also starts with no call, and has no end: the view must stay
  right. The state of the view says all that an operation would.

### Only a flag that says work is going on, as `reconciling` in AIP-128

- One field less, but a client could not see that the view is new, or that a person must help.

### A queue of steps, saved in the database

- It can resume at the exact step. But the steps are out of date as soon as a list or folder changes, and
  the saved queue can be wrong. To compare again is always right.

### Terraform's way: show a plan, and wait for approval

- Safer for a large change. But each heart would need an approval. Nothing is lost by a change of a view,
  because the originals stay.

## Consequences

- All of a view must be compared after each change. The index makes this one query.
- After a change by hand in a view, RefreshView or the next scan puts back what grooverr had made. A song that was put there
  by hand has no original, so it stays, and is a problem to look at.
- The game can read a view while songs come and go. The user sees some of them until the next reload.
- Tests stop the work at every step, and check that the next run ends with the right folder.
