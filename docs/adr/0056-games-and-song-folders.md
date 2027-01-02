---
status: accepted
date: 2027-01-02
---

# ADR-0056: Games and song folders are resources

## Context

- To start Grooverr beside a game, a person must know the folders of the game, and set each of them in a variable or a mount.
- A mistake is silent. With the whole folder of DeadSync as `/data`, the library is empty and nothing says why. Without a mount, all looks right,
  and is lost with the container.
- An agent can call the API, but it cannot change the variables of a container.
- People have more than one of each: songs on two disks, or a release of DeadSync beside a version for development.
- One folder for packs and one for profiles cannot say this. And the songs are not part of a game: StepMania, ITGmania, Etterna and
  DeadSync can all read the same ones.

## Decision

**Start Grooverr with access to one folder. All else is said in the API: which `Game`s and which `SongFolder`s are in it.**

| Resource     | Is                                                        | Path                | Has                          |
| ------------ | --------------------------------------------------------- | ------------------- | ---------------------------- |
| `SongFolder` | A directory with packs                                    | `song-folders/{id}` | Packs                        |
| `Game`       | A game that somebody plays here, with its own data folder | `games/{id}`        | Profiles, courses, playlists |
| `Library`    | All packs of all song folders                             | `library`           | The totals                   |

- **Neither owns the other.** Two games can read one song folder, and a song folder can have no game. They are added and taken away apart.
- **Both have an order,** `position`. The first song folder is the one that a playlist means, if several have the same pack. The first game that can be written gets new courses, playlists and
  players, if a call names no other.
- **A download always names its song folder.** The API has no default and never chooses, so it is clear in the call and in the answer where the songs are. An upload names it in `?song_folder=`. Another try goes to the same one.
- **To write `position` moves one,** and the others make room in the same call. So no batch is needed.
- **The other paths stay.** A pack has a field `song_folder`, a playlist and a course a field `game`, and a play the field `games`. A parent would be in every path, also for
  those who have one.
- **To take one away changes no file.** To add it again brings all back, because hearts, plays and lists are in files.

### Song folders

- **The name** comes from the games: their folder is `Songs`, and DeadSync calls more of them `AdditionalSongFolders`.
- **The state, the problems and the space are here** and not in the library. One disk that is gone does not stop the other.
- **The same pack in two song folders is two packs,** and their songs are copies ([ADR-0020](0020-duplicates.md)). A heart on a pack is on its folder name, so it counts for both.
- A pack that is moved to another song folder is a new pack with a new path. Its hearts, plays and lists find it.
- One song folder cannot be inside another.
- **To begin with no songs, a caller gives no directory,** and Grooverr makes its own ([ADR-0018](0018-deployment.md#folders)). A caller cannot know if the server runs in a container.

### Games

- **A game is a data folder, and not a machine or a program.** Two copies with a data folder each are two games. Ten machines that sync one folder are one.
- **`type` says which game it is,** such as `DEADSYNC`. It is chosen at the start and never changes. A field that only some types have is flat on the game, with a rule for the type ([ADR-0013](0013-api.md)).
- **The type only chooses how files are read and written.** No feature asks for it, and only [one hint](#other-games-than-deadsync) does ([ADR-0024](0024-inside-or-outside-the-game.md)).
- **The types are DeadSync, ITGmania, StepMania and Project OutFox.** What each can do is [below](#other-games-than-deadsync).
- **The layout is always that of the game,** also on a server that syncs, such as `save/profiles`, `courses` and `playlists` of DeadSync. Grooverr makes that one in an empty folder. It makes none for the other types.
- **`plays_enabled` says if its plays count.** It is on by default, and a person turns it off for a game that is only for tests. Grooverr does not guess that from a name. Off, its plays are
  nowhere, so there are no plays of a second kind. A play that another game or a site has too still counts.
- `game_courses_directories` says where each machine has the courses, for [the score of a course](0005-player-data.md#the-score-of-a-course).

### Other games than DeadSync

**Grooverr reads the players of ITGmania, StepMania and Project OutFox, and writes nothing there.** A design for several games that only one game has used is not tested. Two kinds
of files show what is general. How they differ is in the [research](../research/itgmania-profiles.md).

| Thing             | DeadSync                     | ITGmania, StepMania and OutFox                                                                    | So                                                                                                               |
| ----------------- | ---------------------------- | ------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------- |
| Plays             | A file for each, all kept    | The best three of each chart, and a number of all. StepMania and OutFox also have a file for each | Both are read. What the game did not save is not here                                                            |
| What was played   | The hash of the chart        | The folder of the song, and the difficulty                                                        | Without the song, the play and the heart are listed, and `unresolved_chart` has the text of the file             |
| Time of a play    | In UTC                       | Local, with no time zone                                                                          | `Game.time_zone`                                                                                                 |
| Holds and rolls   | Two numbers                  | One number for both                                                                               | The number of the holds if no roll was held, and else unknown: a guess would part a play from its copy on a site |
| Score of a course | A hash of the full path      | The path in the data folder                                                                       | No `game_courses_directories`                                                                                    |
| Hearts            | On charts, packs and series  | On songs. In a file of the theme Simply Love, and for OutFox in the file of the scores            | A heart on each chart of the song                                                                                |
| Playlists         | Of a player and of everybody | Of a player, in the theme Simply Love. Those of everybody are in the theme                        | Only those of a player                                                                                           |
| Who somebody is   | `Guid`, a UUID               | `Guid`, 16 characters, from the first play on                                                     | The UUID that the import of DeadSync makes of it, so both are joined                                             |
| Where the data is | The XDG folder               | A hidden folder in the home                                                                       | `Library.data_directories` can be several                                                                        |

- **They are never `writable`,** and that is all that the rest of Grooverr knows. So each rule for [read-only](#read-only) holds: nothing is offered that cannot work, and new lists and players go to
  the first game that can be written.
- **They share one reader,** because they write the same file, with small differences. They are three types, because people know their game by its name, and the games can part.
- **The code is that of the import of DeadSync,** the crate `deadsync-import`: for the file of the scores, a score, and the `Guid`. Its function for a whole profile is not used, because it opens the
  [login keys](0005-player-data.md).
- **Each look finds the charts of the scores and hearts again.** Songs come and go, and the files name only their folders. So nothing of it is saved but the result. A file that did not change is
  not read again: it stays in memory.
- **OutFox can change without notice,** because its source is closed. What does not fit is a problem of the profile, and not an empty list.
- **The page tells a player of ITGmania that plays can be missing, and how to keep all:** `DisableUploadDir=0` in its `Preferences.ini`. Grooverr does not write it. This is the one text that depends on the type.
- **There is no number of the missing plays.** Nobody can get them back, so the hint is enough.
- **Not now:** to write hearts, playlists and courses there. The game writes its whole file of scores at the end of a song, so that one is never written.
- **Not now:** to remember scores that the game dropped.

### Profiles and players

| Is              | What                                                   | Example                    |
| --------------- | ------------------------------------------------------ | -------------------------- |
| **User**        | Who logs in, and what they may do                      | `users/alice`              |
| **Player**      | The person who dances. Has the hearts, lists and plays | `players/{id}`             |
| **GameProfile** | What one game knows about them, in its files           | `games/{id}/profiles/{id}` |
| **SiteProfile** | What one site knows about them. Was `SitePlayer`       | `sites/{id}/profiles/{id}` |

- **Each profile of a game belongs to one player.** A new one gets a player of its own, until somebody joins them. `GameProfile.player` says whose it is, and UpdateGameProfile changes it. The player does not list its profiles: there is one place for it.
- **The same `Guid` in two games is the same person,** and is joined by itself: it is a copy. To clear `player` takes them apart, and Grooverr remembers that.
- **The ID of a player is the `Guid` of its first profile,** and stays when others join. A profile that is taken away and has the `Guid` of another player gets
  `{guid}-{game id}`.
- **To join needs an Editor.** Else a Member could take the hearts and lists of somebody else.
- **Reading puts together, and writing depends on the thing:**

  | Thing             | Shows                                                                | A change goes to                      |
  | ----------------- | -------------------------------------------------------------------- | ------------------------------------- |
  | Heart             | If one of the profiles has it. `Favorite.games` says which           | All profiles that can be written      |
  | Playlist          | Those of all profiles                                                | The one game that has it              |
  | Name and initials | Those of the first profile that can be written, or else of the first | All profiles that can be written      |
  | Play              | All. The same chart at the same time is one                          | To delete one, all files that have it |

### To find them

- **DetectGames and DetectSongFolders look in each of the `data_directories` and two levels down,** and only propose. What they give can go into Create as it is.
  They change nothing, so like Get and List they are `NO_SIDE_EFFECTS`.
- A game is known by files that only it has, such as `save/profiles` for DeadSync, and `Save/LocalProfiles` for the others. Which of the others it is comes from the name of the folder, and is
  ITGmania if that does not say. The person sees it before it is added, and all three are read in the same way. A song folder is known by packs in it. Capitals in the names of folders do not count.
- **They do not open what is not a game or songs,** because without a container `/data` is the data of all programs of the user ([ADR-0018](0018-deployment.md#folders)). They look only at the names
  of files until one fits, skip hidden folders that are not of a game, and the one of Grooverr's own state, and `other_directories` then has only the first level.
- **Nothing is added without a person.** A backup of a game looks like a game.

### The limit of the API

- **A directory must be one of the `data_directories` or below one,** after links are followed. In a container, that is `/data`. So no call can point Grooverr at another part of the server, and the one who starts the server
  chooses what it can see.
- Only an Admin can add, change or take away a game or a song folder. An agent can be one ([ADR-0012](0012-users-and-rights.md#a-key-for-an-agent-on-the-server)).

### The first start

**A person and an agent take the same steps, and each step can be done by either.**

| Step                   | A person                                      | An agent                                                               |
| ---------------------- | --------------------------------------------- | ---------------------------------------------------------------------- |
| 1. Give it a folder    | Changes one path in the command of the README | Finds the game on the computer, and starts the container after a yes   |
| 2. Make the first user | Chooses a name and a password on the page     | Asks the person to do that, or uses a password from a store of secrets |
| 3. Say what to use     | Confirms the list of what was found           | `create-api-key`, Detect, asks, and Create                             |
| 4. Say who you are     | Chooses a player, or nobody                   | Asks, and UpdateUserAccess                                             |
| 5. Get the first songs | Discover, or the prompt for an agent          | The guide "Start a library", if there are none                         |

- **The next step comes from what is there,** and no progress is saved: no user, then nothing added, then a user who is no player. So one can go on where the other
  stopped.
- **Step 4 comes after step 3,** because profiles are read only when their game is added. "Nobody" is an answer, and the page does not ask again in that browser.
- **The game is mounted below `/data`,** such as at `/data/deadsync`, so that a second one or a disk has a place.
- **The README has a prompt for an agent,** because before step 1 no server has a guide. It leads to the guide "Set up Grooverr" in the repo, which the server has too.
- **An agent fills in `game_courses_directories`,** because it made the mount and knows the path on the machine of the game.

**Each hint is in the API, and the page shows the same one.**

| What is wrong                | The hint                                                                        | Where                                                   |
| ---------------------------- | ------------------------------------------------------------------------------- | ------------------------------------------------------- |
| Nothing is mounted           | All is lost with the container, and how to mount. The page offers no new folder | `STORAGE_NOT_KEPT` in Detect and health                 |
| Nothing was found            | What is there, and what was looked for                                          | `other_directories` of Detect                           |
| Another user owns the folder | The number of both users                                                        | `NOT_WRITABLE` in Detect, in the resource and in health |
| It is mounted as read-only   | What works and what does not, one time. Not a warning                           | `writable` is false, and there is no problem            |
| Songs, and no game           | Search and sound work. Hearts, lists and scores need a game                     | ListGames is empty                                      |

### Read-only

**A folder that is mounted as read-only is a choice, and not a fault.** It is how somebody tries Grooverr without trust, and how a library on a server can be shared.

- **The mount is the setting.** There is no second one in Grooverr, because only the mount can promise that nothing is changed.
- **Grooverr asks the system, and never writes a file to try:**

  | Order | Question                              | If yes                                                                       |
  | ----- | ------------------------------------- | ---------------------------------------------------------------------------- |
  | 1     | `statvfs`: has the mount `ST_RDONLY`? | Read-only. `writable` is false, with no problem and no health issue          |
  | 2     | `access`: may this user not write?    | A fault. `writable` is false, with the problem `NOT_WRITABLE` and both users |
  | 3     |                                       | `writable` is true                                                           |

- **It asks again** at each refresh, and before each write. So a new mount needs nothing but the restart of the container.
- **For each song folder, game and profile apart.** So the songs can be read-only and the profiles not, which is the best start for many: hearts and lists work, and no song can change.
- **A call that would write fails with `READ_ONLY` before it starts,** and so says to an agent that there is nothing to repair.
- **The work in the background leaves these folders alone:** it deletes no half files, makes no `._grooverr`, and keeps a lost heart until it can write it. It logs no error.
- **The page does not offer what cannot work.** It hides the buttons, and not what is there: a heart shows, but cannot be pressed. Settings says "Read-only" at the folder, and what that means.
- **In Discover, "Get" becomes a link to the page of the site,** if there is no song folder to write to. All else of Discover works.

| Works with all folders read-only                                                          | Needs to write                                                  |
| ----------------------------------------------------------------------------------------- | --------------------------------------------------------------- |
| Search, sound, preview, scores, Discover, plays from sites, the check of the sync, health | Hearts, lists, courses, names, downloads, corrections, deletion |

- **Known limits:** a disk that Linux itself makes read-only after an error looks like a choice. And a folder of a network disk that refuses only at the write is found only then.

### The page

- **One of each is invisible.** Labels, filters and choices for a game or a song folder show only when there are two. There is no simple or advanced mode.
- **The start page leads to the first start,** while an Admin has added nothing, or has not said who they are. All other pages stay open, such as Settings and health.
- **A new, empty song folder is proposed only if there are no packs and nothing is in the way.** It is in the folder of DeadSync if that is there, and else one of its own. If there is something else in the folder that
  Grooverr was given, it is perhaps the wrong one, and a person chooses the new one themselves.
- Settings has two lists, each with its own button to add. After a game with songs of its own is added, the page offers to add those too.
- Players of the games are in Settings, on the page for people: each with who it is. To choose the same person for two of them joins them, and "Somebody else" separates them.
- Scores are of a player, and can be filtered by source: a game or a site. The numbers of each level are those of all sources, so they do not show then.
- **A new list asks for its game only if there are two that can be written.**
- **Discover has one choice, "Download to", if there are two song folders that can be written.** It is for "Get", links and uploads, and the browser remembers it. At first it is the first of them. So "Get" stays one press. The rest of an
  incomplete pack always goes to the folder of that pack, and the list of downloads names the folder of each.
- **Each play can show its source,** such as "DeadSync" or "ArrowCloud", in a column "Source" that is hidden at first. The word is not "Game", because a play can be only on a site, which does not say
  which game it was.

### What goes

- The variables `GROOVERR_PACKS_DIR`, `GROOVERR_COURSES_DIR`, `GROOVERR_PLAYLISTS_DIR`, `GROOVERR_PROFILES_DIR`, `GROOVERR_GAME_COURSES_DIRS` and
  `GROOVERR_SITE_CACHE_HOURS`.
- After the upgrade there is no game and no song folder, and the page shows what it found, as at a first start.

## Alternatives considered

### Several libraries

- Each with its own packs, as in Plex. But a person wants to search all their songs, and each list, heart and agent would first have to choose a library.

### A library with a type, such as DeadSync or ITGmania

- One step to set up. But songs have no type: the same folder serves several games. And two games with one song folder would be two libraries with the same songs.

### Song folders below a game

- It looks like the folders on the disk. But a shared song folder has no right place, and somebody without profiles needs a game for nothing.

### The game in each path, such as `games/{id}/players/{id}`

- Clear which game. But one person in two games would be two people, with half of the plays each.

### `GameFolder` and `Folder` as names

- The data folder is where a game keeps its things, and not what it is: a person says "my DeadSync". `Folder` alone says nothing, because a game has one too.

### Only find the folders, with no resource

- Less to build. But it cannot ask, so a backup or a second game gives a wrong library, and there is no place for a name, an order or a problem.

### A switch for read-only in Grooverr

- It needs no new start. But it is a promise of a program that the person does not trust yet, and it can disagree with the mount.

### Write a small file to see if that works

- The surest way. But a sync tool would send it to the game, and somebody who only looks would find a changed folder.

### Directories anywhere on the server

- No need for one folder above all. But then a stolen key of an Admin can read and write all that the program can.

## Consequences

- Each change of a file must know its song folder or game. This is most of the work.
- The directories, the order and who is who are only in the database. Without a backup of it, a person sets them again. Nothing of the players is lost.
- Two disks must both be mounted below `/data`.
- The paths of all packs, courses and playlists change one time.
- **The upgrade to this asks a person again** for the folders, and for their profiles on sites, because those tables have new names ([ADR-0026](0026-database-migrations.md#while-the-project-is-unstable)). Users, keys, which player a
  user is, where packs came from and all files stay.
- **Left out for now:** CreatePlayer in another game than the first, to copy a playlist to another game, to move a pack between song folders, and to warn of song folders in the settings of
  the game that Grooverr cannot see.
