---
status: done
done: 2027-01-02
design:
  - ../adr/0057-games-and-song-folders.md
  - ../prd/existing-library.md
  - ../prd/first-library.md
  - ../prd/players.md
---

# Plan: Games and song folders

Issue: [#219](https://github.com/odsod/grooverr/issues/219)

## Goal

- Run Grooverr, give it access to the files, and do the rest through the API, by page or by agent.
- Several song folders and several games. One person can have a profile in each game.
- ITGmania, StepMania and Project OutFox are read too.

## How the work is cut

- One pull request with a commit for each step, because a release between them would make people set up their server two times.
- Each commit builds, and passes its tests. It takes its part of the schema, and the page follows with the smallest change until step 8.

## Steps

### 1. Names

- `SitePlayer` → `SiteProfile`, `site_players` → `site_profiles`, `PROFILES`, `SITE_PROFILE_MISSING`, and `CREATING` → `INITIALIZING` for sites.
- The parent fields (`user`, `player`, `site`) that the schema has now, in each `from_row`.
- Modules and tables too: `site_player.rs` → `site_profile.rs`, `up.sql`, `grooverr-sites`, `tests/api/structure.rs`, `web/src/players/`, `web/e2e/`.

### 2. Song folders

- **Tables:** lasting `song_folder` (path, name, directory, position, times). In the index, its state takes the place of the one row in `library`. `pack` gets `song_folder`, and is unique by song folder and folder name.
- **New `song_folder.rs`,** with `library.rs` as its model. `library/refresh.rs` stays where the work is, and runs for one folder: `run(app, song_folder, progress)`. `Library` becomes the small singleton.
- **One function gives the directory of a song folder.** It replaces all uses of `config.packs_dir`: `pack.rs`, `song.rs`, `download/`, `song/preview.rs`, `library/{refresh,watch,measure}.rs`, `app/order_series.rs`, `app.rs`.
- **Which copy a list means is one fact:** a column on `pack`, written by the existing `pack::settle`, says if it is the first with this folder name by `position`. The joins by folder name in `playlist.rs`,
  `course.rs` and `server/functions.rs` use it. Else each song would show twice.
- **Pack IDs** come from the song folder and the folder name. `origin` stays by folder name, so what is known of old packs survives. It goes only with the last pack of that name.
- Downloads and uploads have a `song_folder`, with a staging folder in each. `BUSY` if one writes there when it is moved or taken away.
- One watcher for all directories. It follows when they change. One job for each folder.
- `position` moves the others in the same transaction. One helper, which `game` uses too.
- `GROOVERR_PACKS_DIR` and `RefreshLibrary` go. `GROOVERR_SITE_CACHE_HOURS` becomes a constant, which tests can still set in `Config`.

### 3. Games and their profiles

- **Tables:** lasting `game`. In the index `game_profile`, with its folder, name, initials, problems, `writable` and `play_count`. `playlist` and `course` get `game`.
- **New `game.rs` and `game_profile.rs`.** The reading code moves from `player/files.rs`. `read_small_folders` in `app.rs` goes through the games.
- `config.{profiles,courses,playlists}_dir` and `game_courses_dirs` become folders of a `Game`, found by name without regard to capitals, in the layout of DeadSync (`save/profiles`).
- `CreateGame` reads before it answers, so that step 4 of the first start can list the players. In an empty folder it makes the folders, only for `DEADSYNC`.
- The rule "nothing left is a problem" is now for each game.

### 4. One player with several profiles

- **Tables:** lasting `profile_player` (game, `Guid`, player), one row for each profile. It holds joins and splits, so no second list is needed to remember a split.
- `UpdateGameProfile` with `player`, `PLAYER_IN_USE`, the join by `Guid`, and the ID `{guid}-{game id}` after a split.
- **Hearts:** a row for each profile, and `favorite` becomes an SQL view that groups them by player. The queries that use it stay as they are. A write goes to all profiles that can be written.
- **Edits that the game can write over** (`player_edit`) are for a profile and no longer for a player.
- **Plays:** `Source::Game` in `grooverr-core/src/play_match.rs` gets the game, and `play/records.rs` reads the score files of all profiles whose game has `plays_enabled`. The rule for matching stays.
  `Play.games` is saved as `sites` is. DeletePlay deletes in all games, or fails before the first.
- Name and initials: to all profiles that can be written.

### 5. Find them, and the first start

- `GROOVERR_DATA_DIR` is now what Grooverr can see. Without it: `$XDG_DATA_HOME`, and `~/.itgmania`, `~/.stepmania-5.1`, `~/.project-outfox` if they are there.
- `DetectGames` and `DetectSongFolders`: two levels down, names of files only, and reuse of `library/refresh/misplaced` for what a folder with packs is.
- Each `directory` must be below a `data_directory` after links are followed. Checked in Create and Update.
- `STORAGE_NOT_KEPT`, from `/proc/self/mountinfo` in a container, for the data and for `/config`.
- `Dockerfile`: `/config` with mode 1777. The database file is 0600.

### 6. Read-only

- `check_writable` in `server/files.rs` becomes one function with three answers: can be written, read-only (`statvfs`), or no rights (`access`, `NOT_WRITABLE` with both users).
- **One check before each write** of a song folder, game or profile, with the error `READ_ONLY`. Background work uses the same answer and leaves these folders alone.
- After step 4, so all writers are in their final form.

### 7. ITGmania, StepMania and OutFox

- New module in `grooverr-deadsync`, with the crate `deadsync-import` at the same commit: `parse_song_scores`, `parse_favorites_text`, `normalize_song_dir`, `read_source_guid`.
  **Never `read_profile_dir`:** it opens the login keys.
- Reads `Save/Upload/` first, then `Stats.xml`, and gives the same records as the reader of DeadSync. So steps 3 and 4 need no special case.
- A score keeps the text of its song and difficulty, and its chart is found again after songs change. Without one, that text is `unresolved_chart`.
- Times with `Game.time_zone`. The names of OutFox (`StepsType_Dance_Single`) are changed before the chart is looked for.
- Fixtures are made up, from our own test plays. Nothing of a real person.

### 8. The page

- **First start:** after the first user, the list of what was found with a button to confirm, then "Who are you?". The next step comes from what the API has.
- **Settings, Library:** the lists of song folders and games, each with "Add", edit, order and take away. `library-card.tsx` becomes the card of a song folder.
- **Settings, People:** the profiles of a player, and to join or separate them.
- **Scores:** a filter and a hidden column "Source".
- **With one of each, none of this shows** outside Settings and the first start.
- Read-only: no buttons that fail, and "Get" is a link to the site. The hint about `DisableUploadDir=0` for ITGmania.
- Each new component has a fixture, and looks like its neighbors in `web/src/settings/`.

### 9. Guides and the rest

- README: one mount at `/data/deadsync`, and the prompt for an agent. New guide "Set up Grooverr". Correct `install.md`, `start-a-library.md` and `skills/grooverr`.
- `examples/dev.rs` and `validate.rs` with the new setup. New screenshots for the PR, computer and phone, made-up data.
- Close the plan, and correct each document that the code proved wrong.

## Tests

- `tests/api/support/mod.rs` makes one song folder and one DeadSync game through the API, in the layout of the game. Tests use helpers such as `server.packs()` and `server.profiles()`, and not paths of their own. About 30 files change, mostly by search and replace.
  `web/e2e/server.ts` does the same.
- New files: `song_folders.rs`, `games.rs`, `game_profiles.rs`, `detect.rs`, `read_only.rs`, `itgmania.rs`.
- Each criterion AC-12 to AC-23 of the PRD gets its test, named so that `mise run criteria` finds it. AC-16 is manual.
- The two hard cases get tests first: one pack in two song folders, and one play in two games and on a site.

## Verification

1. After each step: `mise run check` and `mise run test`.
2. Before the PR: `mise run build`, all page flows, `mise run criteria`.
3. `mise run validate <folder>` with a real library, and the time of a refresh before and after. It must not get slower.
4. The image, by hand: no mount, empty folder, folder of another user, all read-only, and two games with one shared song folder. Compare hashes and times of all files before and after.
5. AC-16: an agent in an empty container follows only the prompt of the README.
6. A review of the Rust part and one of the page, each by a fresh reviewer, for simplicity.

## Risks

- **An upgrade loses more than the folders.** After it, people confirm their folders and link their player on ArrowCloud again, because that table gets another name. Users, keys, the link of a user to a player, origins and all
  files stay. The release notes say so.
- **The paths of packs, courses and playlists change once.** Old links stop working.
- **The branch is long.** Rebase at each step, because other work lands in the same files.
- **OutFox can change its files.** Then the profile has a problem, and nothing else breaks.

## Not in this plan

Write to ITGmania, copy a playlist to another game, move a pack between song folders, CreatePlayer in a chosen game.

## Progress log

- 2027-01-02: Plan accepted.
- 2027-01-02: Steps 1 and 2 are done: the names, and song folders with their state, downloads and watcher.
- 2027-01-02: Steps 3 and 4 are done, as one commit because they share their tables: games, their profiles, and one player with several of them.
- 2027-01-02: Step 5 is done: what is in the way at the first start, and the folder of the cache.
- 2027-01-02: Step 6 is done: one test makes each call that writes with all folders read-only, and compares all files.
- 2027-01-02: Step 7 is done: ITGmania, StepMania and Project OutFox are read, with files as the games wrote them in our own plays. The type comes from the name of the folder, not the logs.
- 2027-01-02: Step 8 is done: the first start, the two lists in Settings, who is who in the games, the source of scores, and the page for read-only folders.
- 2027-01-02: Step 9 is done: the README, the guide "Set up Grooverr", and a test of the image that adds a game with a read-only mount. A key from `create-api-key` has the role of its user, as ADR-0012 says.
- 2027-01-02: The image was tried by hand with no mount, an empty folder, a folder of another user, and two games with one shared song folder, each with rights to write and without. Each gives its hint, and no file of a game changed.
- 2027-01-02: AC-16 passes. An agent with only the prompt of the README asked before the start, the key and each thing to add, and linked the player. No password or key was in the conversation, and no file of the game changed. Its questions made the guide clearer.
- 2027-01-02: Two reviews for simplicity found no fault, and ten things to make simpler. All are done.
- 2027-01-02: The maintainer wants it to be clear where a download goes. So `song_folder` is now required in each download and upload, and the page has the choice.
- 2027-01-02: With a real, large library, a correction was three times as slow as before, because the unique key of `pack` began with the song folder. The key is turned around. `validate` now prints the time of the corrections.
