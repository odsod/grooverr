# ADR-0028: Background work

## Status

Proposed

## Date

2026-12-28

## Context

- Four things work without a call that waits: the refresh of a library, the building of a projection, downloads, and the look
  at small folders every 30 s ([ADR-0025](0025-building-projections.md)).
- Each can be stopped, fail, or be asked for again while it runs.
- Agents tend to start a task wherever they need one. Then nobody knows what runs, and a stop loses work.

## Decision

**Each kind of work has one worker. A call never does the work, it only wakes the worker.**

| Worker          | Goes through                 | Is woken by                                                                                     |
| --------------- | ---------------------------- | ----------------------------------------------------------------------------------------------- |
| Refresh         | All libraries                | Start, a change of a file, the night, RefreshLibrary                                            |
| Projections     | The projections              | Start, a refresh that is done, a change of its filter, sync, lists or hearts, RefreshProjection |
| Downloads       | The downloads                | Start, CreateDownload, RetryDownload, an upload                                                 |
| Small folders   | Courses to profiles          | Every 30 s                                                                                      |
| Library changes | The folders of the libraries | The system, when a file changes. It only wakes the refresh                                      |

- **It does one library, projection or download after the other.** They share one disk, so more at the same time is not faster.
- One that fails is tried again later. The worker goes on with the next one meanwhile.

- **To wake is a signal with nothing in it.** The worker looks at what is there and at what must be there, and does the
  difference. So a signal that is lost, or comes twice, does no harm, and nothing is queued.
- **A signal during the work** leads to one more round after it. Ten signals also lead to one. Projections compare again after
  the song that they are at, so a new filter counts at once.
- **What must survive a restart is in the database,** and never only in the signal: the filter of a projection, the row of a
  download.
- **All workers are in one list in `app.rs`.** `server/work.rs` starts and stops them. No other code starts a task that lives longer
  than its call.

### How a worker works

- **In small steps:** one song, or up to 500 rows. After each step it looks if it must stop. On a stop it finishes the step.
- **Files and SQL run on threads for slow work,** never on those that answer calls. Simfiles are read by one thread for each core.
- **A library whose folder is missing, or empty although we know songs in it,** is `FAILED`. Its songs stay in the index, because a
  disk that is not mounted looks the same.
- **Its state** goes to the resource when it changes, and its progress at most once a second.
- **An error that can pass** is tried again as in [ADR-0025](0025-building-projections.md#the-state). All other errors become a
  `Problem` of the resource.
- **A panic, or an error of a whole round,** is a bug of ours. The worker starts again after a minute, and until it has done a round, the server has a health issue with
  `UNEXPECTED`.

### In tests

- The waiting times are values of the server, so a test sets them to almost nothing.
- A test waits for a `state`, with a limit, and never for a time.
- The step after which a worker stops can be set, so a test can stop it at each place.

## Alternatives considered

### A table of jobs, as in crates.io

- It fits work that has an order and an end. Ours is to compare again, and a job from yesterday says nothing about today. The
  downloads have such a table already.

### A worker for each library and projection

- One large projection does not make the others wait. But more must be started, stopped and found, and they wait for the disk anyway.

### A library for actors or schedules

- Four workers need a loop, a signal and a stop. `tokio` and `tokio-util` have these.

### A task for each call that needs work

- Simple. But two calls then build the same projection at the same time.

## Consequences

- Two changes that come close together are done in one round, so nobody can see which of them was done first.
- A large projection makes the others wait.
