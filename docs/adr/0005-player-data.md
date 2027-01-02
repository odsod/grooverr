---
status: accepted
date: 2026-12-28
---

# ADR-0005: Player data is the DeadSync profile

## Context

- Players edit favorites and playlists on a phone or computer, and also press
  the heart in the game.
- DeadSync keeps each player in a profile folder with a permanent `Guid` in
  `profile.ini`.
- It loads favorites with the profile, keeps them in memory, and writes the
  whole file when a heart changes. It reads playlists, but does not write them
  ([research](../research/deadsync-profiles.md#profiles)).

## Decision

Grooverr works directly on the DeadSync profiles of each game. Who a profile belongs to, and what a player with several has, is in
[ADR-0057](0057-games-and-song-folders.md#profiles-and-players).

| Data                                                           | Writer            | Grooverr                                                     |
| -------------------------------------------------------------- | ----------------- | ------------------------------------------------------------ |
| `playlists/*.txt`, in a profile or for everybody               | Grooverr          | Edits                                                        |
| `favorites.txt`, `favorited_packs.txt`, `favorited_series.txt` | Grooverr and game | Edits, and repairs lost edits                                |
| `scores/local/`                                                | Game              | Reads, and deletes a play if a user asks                     |
| `profile.ini`                                                  | Grooverr and game | Reads `Guid` and name, makes a new one, and changes the name |
| `groovestats.ini`, `arrowcloud.ini`                            | Game              | Never opens them: they hold login keys                       |

- Only folders can be players. A file beside them belongs to somebody else, such as the ignore list of a sync tool, and is no problem. What happens when no
  player is left is in [ADR-0025](0025-refreshing-the-library.md#decision).
- A heart is on a chart, a pack or a series, as in the game. A heart on a song is one on each chart of it and of its copies ([ADR-0020](0020-duplicates.md)).
- The database holds no player data, except hearts, names and initials that the game may overwrite, and what has to do with the
  [players of sites](0046-players-of-sites.md#in-the-database) and which profiles are one player.
- **A new player** is a new folder with a `profile.ini`. The game makes the other files itself when it loads the
  profile, also those with login keys. So Grooverr does not touch them.
- **A new name** changes only `DisplayName`, and new initials only `PlayerInitials`. The folder keeps its name.
- **A score is never changed, but a play can be deleted.** Somebody can dance with the profile of another person, and then the play is in the
  wrong history.
  - Grooverr deletes the file of the play, and `index.bin`, where the game keeps the best scores. The game makes that again from the plays that
    are left ([research](../research/deadsync-profiles.md#profiles)).
  - It cannot be put back. A game that runs has the best scores in memory, and can still show the old one.
  - Not now: move the play to the right player, or a button in the web page.
- **No player is deleted in Grooverr.** The scores and login keys would be gone.

### The score of a course

DeadSync keeps it under a hash of the full path of the `.crs` file on its own machine, and not with a name
([research](../research/deadsync-profiles.md#courses)). In a container or on another machine, that path is not the one of Grooverr.

- **Each game says where its machines have the courses:** `game_courses_directories` ([ADR-0057](0057-games-and-song-folders.md#games)). Grooverr works
  out the hash of each course in each of these folders, with the function of DeadSync, and so finds the course of a score.
- The folder of the server always counts too. So there is nothing to set if the game has the same path.
- Without the folder of a game, its plays have `unresolved_course`, as those of a course that is gone.
- **Known limit:** a course file with a new name or place loses its old scores, also in the game.

### Lost edits in favorites

The game can overwrite an edit that Grooverr made while the player was active.

- Grooverr remembers each of its edits until a file written by the game
  includes it.
- If the game writes a file without that edit, Grooverr applies it again. The game writes its whole list after each change by the
  player, so another thing is different too.
- **If that edit is the only difference, the player took it back in the game,** and it stays so.
- New names and initials work the same way: while the player is active, the game writes the old ones back. Any other name in the
  file is a choice in the game, and stays.
- Known limit: if the player removes that favorite and changes another one within 30 s, it comes back once.

### Conflict copies

If the game and Grooverr change a file while they are not connected, a sync tool keeps one version and puts the other beside it
([ADR-0006](0006-file-sync-is-external.md#conflict-copies)). Then an edit of the game can be only in the copy.

- **Grooverr names it, and changes nothing.** Each copy is a problem of its profile, with the charts, packs and series that have a heart only
  there, or the other name and initials. The person sets again what they want, and deletes the copy.
- A copy of a playlist is a problem too, and is not read as a playlist.
- Not now: a merge, a call that deletes the copy, and a field with the charts for a button.

## Alternatives considered

### Merge the hearts of a conflict copy

- No work for the person. But a tool can keep old copies, and one of them brings back hearts that the player removed since.

### Guess the folder of the courses on the machine of the game

- No setting. But the normal folder has the name of the computer's user in it, and a portable game can be anywhere.

### Database as the truth, with export to the game

- Two copies of each fact, and a merge in both directions.

### Only the game or only Grooverr can change favorites

- No conflicts, but one of the two places loses the heart.

### An agent on the game machine that merges before the game starts

- One more program to install and update. The repair above needs none.

## Consequences

- A favorite follows its chart when a pack gets a new name. A playlist entry
  does not, and is then unresolved ([ADR-0013](0013-api.md)).
- A backup of the profiles folder holds almost all player data.
