---
date: 2026-12-28
sources:
  - https://github.com/itgmania/itgmania
  - https://github.com/pnn64/deadsync
  - https://github.com/pnn64/rssp
---

# CRS, the course file

Studied 2026-12-28. A `.crs` file is a course: songs played in a row. An entry names a song, or has a rule
that picks one. The rules are a small query language that began in StepMania.

- **There is a written standard:** `Docs/CourseFormat.txt` in ITGmania and StepMania. It leaves out some
  behavior, which is here from the code.
- The game runs a rule, against all songs that it has. Nothing in the file says which song was picked.

## The file

```text
#COURSE:My course;
#LIVES:4;
#SONG:In The Groove/Anubis:Challenge:;
#SONG:*:8..10:showcourse;
#SONGSELECT:GROUP=In The Groove,In The Groove 2:METER=8-9:SORT=FewestPlays,1;
```

| Tag                    | Means                                               |
| ---------------------- | --------------------------------------------------- |
| `#COURSE`              | The name. DeadSync does not read a file without it  |
| `#SCRIPTER`            | Who made it                                         |
| `#LIVES`               | Lives in place of the life bar                      |
| `#GAINSECONDS`         | Seconds that a song adds, for a course against time |
| `#REPEAT:YES`          | Starts again after the last song                    |
| `#METER`               | The level of the course                             |
| `#MODS`                | Changes to the arrows at a time in the next song    |
| `#SONG`, `#SONGSELECT` | One entry each, in order                            |

- The type follows from these: repeat is endless, else lives is "oni", else seconds is "survival", else
  "nonstop".

## `#SONG:<song>:<steps>:<modifiers>;`

| Song                        | Picks                                                     |
| --------------------------- | --------------------------------------------------------- |
| `In The Groove/Anubis`      | That song: the folder of the pack, and of the song        |
| `Anubis`                    | The song with that name of the folder, in any pack        |
| `*`                         | A random song                                             |
| `In The Groove/*`           | A random song of that pack                                |
| `BEST3`, `WORST3`           | The third in the order of most plays, or of fewest plays  |
| `GRADEBEST3`, `GRADEWORST3` | The third in the order of best grades, or of worst grades |

- **Steps** is a slot (`Beginner`, `Easy`, `Medium`, `Hard`, `Challenge`, `Edit`), a level (`9`), or a range of
  levels with **two dots** (`8..10`). Old names of slots also work, such as `Expert` for `Challenge`.
- **Modifiers** have `,` between them: `showcourse` and `noshowcourse` show or hide the song before it is
  played, `nodifficult` stops a change of the slot, `award2` gives two lives, and others are options of the
  game, such as `2x`. Entries with `*` are hidden if nothing else is said.

## `#SONGSELECT:<NAME>=<value>:<NAME>=<value>;`

A song must fit all parts. All parts can be left out. One chart must fit both `DIFFICULTY` and `METER`.

| Part         | Value                                                                           | Example               |
| ------------ | ------------------------------------------------------------------------------- | --------------------- |
| `TITLE`      | List. The folder, the title, or the title in Latin letters                      | `TITLE=Anubis`        |
| `GROUP`      | List. The folder of the pack                                                    | `GROUP=In The Groove` |
| `ARTIST`     | List. The artist, also in Latin letters                                         | `ARTIST=Kommisar`     |
| `GENRE`      | List. The tag `#GENRE`, which most songs do not have                            | `GENRE=J-Pop`         |
| `DIFFICULTY` | List of slots                                                                   | `DIFFICULTY=Hard`     |
| `METER`      | Range of levels                                                                 | `METER=8-9`           |
| `BPMRANGE`   | Range. All of the tempo that the game shows must be in it                       | `BPMRANGE=120-160`    |
| `DURATION`   | Range, in seconds                                                               | `DURATION=90-125`     |
| `SORT`       | An order and a place: `MostPlays`, `FewestPlays`, `TopGrades` or `LowestGrades` | `SORT=MostPlays,3`    |

- **A list** has `,` between values, and one must fit. Text must be exactly the same, also in capitals.
- **A range** is one number, or two with **a dash**. Both ends are in it.
- **Escape** `,` `:` `=` `;` and `#` in a text with `\`, such as `TITLE=thank u\, next`.
- `MODS`, `GAINSECONDS` and `GAINLIVES` can also be there. They do not pick a song.
- Without `SORT`, the pick is random.

## How the game picks

1. It finds all songs with a chart that fits, for the pads that the player uses.
2. It takes the last song away, so that no song comes twice in a row. An endless course first plays all
   that fit.
3. It takes the place in the order, or a random one. If there is no such place, the entry is skipped.
4. If the player chose a harder or easier course, it moves to the next slot of that song, if there is one.

In DeadSync, the orders count all profiles together, and not the one who plays:

- **Plays:** all local plays of all charts of a song, also those that were not passed.
- **Grades:** the best score of each chart, of any profile, for the charts of the style that is played.

## Mistakes that give no error

Tested with `rssp`, the parser of DeadSync. The ITGmania column is read from its code.

| Text                          | DeadSync                               | ITGmania                         |
| ----------------------------- | -------------------------------------- | -------------------------------- |
| `#SONG:*;`, no steps          | The entry never plays                  | Levels 3 to 6                    |
| `#SONG:*:8-10:;`, a dash      | The entry never plays                  | Level 8 only                     |
| `#SONGSELECT:METER=8..9;`     | The entry is left out                  | Not checked                      |
| `#SONGSELECT:METER=9-8;`      | The entry is left out                  | The entry is left out            |
| `#SONGSELECT:LEVEL=9;`        | **The part is ignored: any song fits** | The same, with a line in the log |
| `#SONGSELECT:DIFFICULTY=Hrd;` | **The part is ignored: any slot fits** | The same, with a line in the log |
| `#SONGSELECT:SORT=MostPlays;` | The entry is left out                  | The entry is left out            |
| `#SONG:best3:Medium:;`        | A song with the name `best3`           | The same                         |
| `#SONG:BEST OF/Song:Hard:;`   | That song                              | The most played song             |

## In use

- In one library with 72 course files, 70 could be read. All 357 entries name a song, 354 of them with the
  pack. None has a rule. The other 2 files have no `#COURSE`.
- The courses that come with ITGmania use `*` and `BEST1` to `BEST16`.

## Compared with our filters

| Rule                                  | Filter of ListCharts                                               |
| ------------------------------------- | ------------------------------------------------------------------ |
| `GROUP`, `TITLE`, `ARTIST`            | `in_song()`, `display_name`, `artist`                              |
| `DIFFICULTY`, `METER`                 | `steps.exists(s, ...)`                                             |
| `BPMRANGE`, `DURATION`                | `min_bpm`, `max_bpm`, `length_seconds`. The shown tempo can differ |
| `GENRE`, `SORT`, `BEST3` and the like | None                                                               |

## Method

- ITGmania, branch `release`, commit `8a3bf8884acd`: `Docs/CourseFormat.txt`, `src/CourseLoaderCRS.cpp`,
  `src/Course.cpp`, `src/SongUtil.cpp` and `src/Difficulty.cpp`.
- DeadSync, commit `c0bff877aee7`: `crates/deadsync-simfile/src/course.rs` and `course_selection.rs`.
- `rssp`, commit `602e08d45cf1`: `crates/rssp/src/course.rs`. 25 entries were given to `parse_crs`.
- For the orders, in DeadSync at the same commit: `crates/deadsync-shell/src/profile_load.rs`, and `local_store.rs` in `crates/deadsync-score/src`.
- Not checked: any rule in a running game.
