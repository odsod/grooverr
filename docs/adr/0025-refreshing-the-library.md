---
status: accepted
date: 2026-12-29
---

# ADR-0025: Refreshing the library

## Context

- The index says what is in the folders of the user ([ADR-0021](0021-database-model.md)). The user, the game
  and sync tools change these folders at any time.
- Terraform and Kubernetes have the same task: compare what must be there with what is there, and do the difference. Google has
  rules for the API of such resources ([AIP-128](https://google.aip.dev/128)).

## Decision

**The folders of the user say what must be in the index. Grooverr compares, and does the difference, again and again.**

- **It always compares again.** There is no list of steps to remember. So to resume after a restart, to try again after an error, and to
  follow a new change are all the same thing.
- **A refresh looks through a whole song folder,** and reads a song only if its files have another size or time than before.
  Without changes, that takes less than a second on a local disk. So there is no list of what changed.
- **It starts by itself:**
  1. at the start of the server;
  2. when a file changes, once the folder has been quiet for 10 s, so that a pack is copied to the end first;
  3. once a day, in the night, because a network disk often does not report changes.
- **Courses, playlists and profiles** are looked through every 30 s. They are small, and a heart from the game must
  show soon.
- **Nothing left is a problem and not a change.** If Grooverr finds none where there were some before, the index keeps
  what it has, and a health issue names the folder. This is one rule for songs, players, courses and the playlists for everybody.
  - Only what was looked for counts. Other files and folders, such as those of a sync tool, do not make a difference.
  - It does not guess if a disk is gone or a person deleted the last one. A person who did deletes the last
    course or playlist in Grooverr too, also if its file is gone. The last player or song stays until another one comes.
  - The song folder is then `FAILED`. Others go on.
  - The playlists of one player are not meant: a player can delete the last one in the game.
  - **Left out:** if a new file comes into the empty folder, something is there again, and the others are gone until the disk is back.
- **A folder at the wrong level is a problem, and not a failure.** The song folder stays `ACTIVE`, and has the problem `WRONG_DIRECTORY` with the folder that is probably right. Grooverr does
  not go there by itself, because the game and downloads must use the same folder. It looks one level down only if it finds no songs. One folder that is not called `Songs`, with all packs in it,
  can be a series, so it says nothing.
- **It adds up the size of all files of each pack, each time.** That needs a look at each file, and reads none. So the number is always that of the disk, and there is no rule for
  what changes it. On a network disk, it makes a refresh of a large library some seconds longer. If a size cannot be read, it is not known, and neither is the sum.
- **An almost full disk is a problem, and not a failure:** `STORAGE_LOW`, if less than 10 GB is free and less than 10% of the disk. 10 GB is room for a large pack and its
  archive. On a small disk, that alone would always warn, and on a large one a part alone would warn much too soon.
  - **Left out:** a setting for it, and to refuse downloads. They fail when the disk is really full.
  - If something else fills the disk, it shows at the next refresh, so up to a day later.
- **What cannot be read is not gone.** A pack, song, playlist, course or profile that is there but cannot be read keeps what the
  index has of it, and shows a problem.
- **After a correction, the pack is read again at once,** before the call answers ([ADR-0004](0004-original-files.md)). So the answer says
  what is in the files, and not what we meant to write.

### The state

Each song folder is a resource with a state (AEP-216), and the names are those of the standard:

```mermaid
stateDiagram-v2
  direction LR
  [*] --> INITIALIZING: added
  INITIALIZING --> ACTIVE: all songs are read
  ACTIVE --> UPDATING: RefreshSongFolder or change
  UPDATING --> ACTIVE: all songs are read
  INITIALIZING --> FAILED: cannot be read
  UPDATING --> FAILED: cannot be read
  FAILED --> UPDATING: RefreshSongFolder or change
```

| State          | What a client does with it                                                 |
| -------------- | -------------------------------------------------------------------------- |
| `INITIALIZING` | Says that not all songs show yet                                           |
| `ACTIVE`       | Nothing                                                                    |
| `UPDATING`     | Shows how many songs are left, from `pending_song_count`                   |
| `FAILED`       | Shows `problems`, and what a person must correct. It is a health issue too |

- **A health issue of a song folder stays during a refresh,** until the directory was looked at again. Else a warning would go and come back with each change of a file.
- **RefreshSongFolder answers at once,** and the work goes on.
- **`problems` have reasons of their own,** apart from errors of calls ([ADR-0013](0013-api.md#errors-and-problems)).
- **It starts the work at once**, as in Jellyfin. It can be called at any time, and changes nothing if all is right.

## Alternatives considered

### Do the work inside the call

- No states. But a call would take minutes, and a change of a file has no call at all.

### A scan as a resource, with a start and an end

- It is an operation with another name. It says what was done, and not if the library is right.

### `Operation` of AEP-151

- The standard for one long call. But the work also starts with no call, and has no end: the index must stay right.

### Only a flag that says work is going on, as `reconciling` in AIP-128

- One field less, but a client could not see that the library is new, or that a person must help.

### A queue of steps, saved in the database

- It can resume at the exact step. But the steps are out of date as soon as a file changes. To compare again is always right.

## Consequences

- A change by hand shows after the quiet time, or the next day on a network disk that does not report it.
- Tests stop the work at every step, and check that the next run ends with the right index.
