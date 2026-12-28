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

**Each thing that has work has one worker. A call never does the work, it only wakes the worker.**

| Worker        | One for         | Is woken by                                                                                     |
| ------------- | --------------- | ----------------------------------------------------------------------------------------------- |
| Refresh       | Each library    | Start, a change of a file, the night, RefreshLibrary                                            |
| Projection    | Each projection | Start, a refresh that is done, a change of its filter, sync, lists or hearts, RefreshProjection |
| Downloads     | The server      | Start, CreateDownload, RetryDownload, an upload                                                 |
| Small folders | The server      | Every 30 s                                                                                      |

- **To wake is a signal with nothing in it.** The worker looks at what is there and at what must be there, and does the
  difference. So a signal that is lost, or comes twice, does no harm, and nothing is queued.
- **A signal during the work** leads to one more round after it. Ten signals also lead to one.
- **What must survive a restart is in the database,** and never only in the signal: the filter of a projection, the row of a
  download.
- **All workers are in `server/work.rs`,** which starts them, stops them and knows them all. No other code starts a task that
  lives longer than its call.

### How a worker works

- **In small steps:** one song, or up to 500 rows. After each step it looks if it must stop. On a stop it finishes the step.
- **Files and SQL run on threads for slow work,** never on those that answer calls. Simfiles are read by a fixed number of
  threads, one for each core, for all libraries together. So a refresh does not slow down the answers.
- **Its state** goes to the resource when it changes, and its progress at most once a second.
- **An error that can pass** is tried again as in [ADR-0025](0025-building-projections.md#the-state). All other errors become a
  `Problem` of the resource.
- **A panic** is a bug of ours. The worker starts again after a minute, and the resource has the problem `UNEXPECTED`.

### In tests

- The waiting times are values of the server, so a test sets them to almost nothing.
- A test waits for a `state`, with a limit, and never for a time.
- The step after which a worker stops can be set, so a test can stop it at each place.

## Alternatives considered

### A table of jobs, as in crates.io

- It fits work that has an order and an end. Ours is to compare again, and a job from yesterday says nothing about today. The
  downloads have such a table already.

### A library for actors or schedules

- Four workers need a loop, a signal and a stop. `tokio` and `tokio-util` have these.

### A task for each call that needs work

- Simple. But two calls then build the same projection at the same time.

## Consequences

- Two changes that come close together are done in one round, so nobody can see which of them was done first.
- One large projection does not stop the others, but all share the disk.
