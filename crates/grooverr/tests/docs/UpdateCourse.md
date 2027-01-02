# UpdateCourse

`POST /grooverr.v1.CourseService/UpdateCourse` with `UpdateCourseRequest`. Answers `Course`. Needs Editor. Changes data.

Changes a course. What the API cannot write stays in the file, such as its banner. What belongs to an entry, such
as `MODS`, stays with the same `song` or `rule`, also in a new order. The file keeps its name, so the course keeps
its path and its scores.

```ts
/** `courses/{course_id}` */
type CoursePath = string;
/** `games/{game_id}` */
type GamePath = string;
/** `packs/{pack_id}/songs/{song_id}` */
type SongPath = string;
/** `charts/{chart_id}` */
type ChartPath = string;

/** The request of UpdateCourse. The course must have the `etag` that you read. GetCourse gives it. */
interface UpdateCourseRequest {
  /** The course. */
  path: CoursePath;
  /** The new values, with the `etag` that you read. */
  course: Course;
  /**
   * The fields to write. If not set, those that `course` has. `entries` and `levels` replace all of them. To go back to
   * the life bar, name `lifeCount` here and leave it out of `course`.
   * Allowed fields: `displayName`, `translitTitle`, `scripter`, `description`, `levels`, `lifeCount`, `endless`, `entries`.
   */
  updateMask?: string;
}

/**
 * Songs played in a row as one play, with one score, from a `.crs` file. Use it for a workout, a contest or a
 * marathon. For songs to choose from, use a Playlist.
 *
 * Each entry is a song, or a rule that picks one when the course starts, such as a random song of a pack. Players
 * have either the life bar or a number of lives, see `lifeCount`.
 *
 * CreateCourse makes one, or a person puts the file there by hand. The game skips a song that it does not have, see
 * CourseService.
 */
interface Course {
  /**
   * The ID is made from the game, and the name and place of the file, such as `weekend-25014b`. It stays when
   * `displayName` changes.
   */
  readonly path?: CoursePath;
  /** When CreateCourse made it. Not set if it was made in another way, such as a file put there by hand. */
  readonly createTime?: string;
  /** When the file last changed. */
  readonly updateTime?: string;
  /** The name in the game. Not set if the file cannot be read. A new course must have one. Not empty. Must be one line. */
  displayName?: string;
  /** Changes with each edit. Send it back in an update, so that no edit of another is lost. Not empty. */
  etag?: string;
  /** What is wrong with the file, such as `INVALID_FILE`. Empty if nothing is. */
  readonly problems?: Problem[];
  /**
   * The game that has the file. It is chosen in CreateCourse and stays. If not set there, it is the first one that is not read-only. An answer always
   * has it.
   */
  game?: GamePath;
  /** The name in Latin letters, if the file has it (`COURSETRANSLIT`). Not empty. Must be one line. */
  translitTitle?: string;
  /** Who made it, as in the file (`SCRIPTER`). Not empty. Must be one line. */
  scripter?: string;
  /** What the file says about the course (`DESCRIPTION`): free text. Not empty. Must be one line. */
  description?: string;
  /** The level of the course for each slot, if the file says it (`METER`). At most 6 items. */
  levels?: CourseLevel[];
  /** How many lives a player has. Not set if the course uses the life bar. 1 or more. */
  lifeCount?: number;
  /** It starts again after the last song. */
  endless?: boolean;
  /** The address of the banner, as a path on this server. Not set if the course has none. Starts with "/". */
  readonly bannerUrl?: string;
  /** The address of the background, as a path on this server. Not set if the course has none. Starts with "/". */
  readonly backgroundUrl?: string;
  /**
   * The length of the music of all songs together, without those that the game skips. Not set if a rule picks a song, or
   * the length of one is unknown.
   * 0 or more.
   */
  readonly lengthSeconds?: number;
  /** What is played, in order. At most 2000 items. */
  entries?: CourseEntry[];
}

/**
 * Something that is wrong with a resource, or with what Grooverr needs, such as a disk. It stays until the
 * cause is corrected, and is then gone. For what is wrong with a call, see `ErrorReason`.
 *
 * If it makes a call fail, the error has the reason `BLOCKED_BY_PROBLEM`, and this message in its details.
 * `INVALID_FILE` and `CONFLICT_COPY` have a `file`, `STORAGE_FAILED`, `SONGS_IGNORED`, `WRONG_DIRECTORY`, `STORAGE_LOW`, `STORAGE_NOT_KEPT` and `NOT_WRITABLE` have a `directory`, and others have none.
 */
interface Problem {
  /** The cause. */
  reason?: ProblemReason;
  /** What is wrong, for a person, with the name of the folder or file. */
  message?: string;
  /** For `INVALID_FILE` and `CONFLICT_COPY`: the full path of the file on the server. Not empty. */
  file?: string;
  /** For `STORAGE_FAILED`, `SONGS_IGNORED`, `WRONG_DIRECTORY`, `STORAGE_LOW`, `STORAGE_NOT_KEPT` and `NOT_WRITABLE`: the full path of the directory on the server. Not empty. */
  directory?: string;
}

/** How hard a course is in one slot. */
interface CourseLevel {
  /** The slot. A player can choose a harder or easier course, which takes the next slot of each song. */
  difficulty: Difficulty;
  /** The level. 0 or more. */
  level: number;
}

/**
 * One song of a course.
 *
 * `rule` and `unresolvedSong` are text from the `.crs` file, in the format of StepMania. The game runs
 * the rule, and Grooverr does not. To search in Grooverr, use the `filter` of ListCharts.
 *
 * To write one, set `song` or `rule`, and which chart: `difficulty`, or `minLevel` and `maxLevel`. Only a rule
 * of parts has neither. An entry that cannot play is an error, but one that is in the file already can stay.
 * Give `difficulty` or `minLevel` and `maxLevel`, not both. `minLevel` and `maxLevel` must both be set, and `maxLevel` not be the lower. For one level, give both the same.
 */
type CourseEntry = {
  /** The title of `song`. Not set for a rule, or if the song is unresolved. */
  readonly displayName?: string;
  /**
   * Which chart of the song is played: the one in this slot. Not set if the course asks for a level, or if
   * `rule` has parts, which say it with `DIFFICULTY` and `METER`.
   */
  difficulty?: Difficulty;
  /**
   * Which chart of the song is played: one from this level. Set only if the course asks for a level and not
   * for a slot. If several charts fit, the game picks one at random.
   * 0 or more.
   */
  minLevel?: number;
  /** To this level. The same as `minLevel` if the course asks for one level. 0 or more. */
  maxLevel?: number;
  /**
   * Options of the game for this song, with `,` between them, as in the file, such as `2x,showcourse`. Send it
   * back as it is to keep it. `showcourse` and `noshowcourse` show or hide the song before it is played: a
   * random one is hidden if neither is there. `nodifficult` keeps the slot if the player chose a harder course.
   * `award2` gives two lives.
   * Not empty. Must be one line.
   */
  modifiers?: string;
  /** How many lives the song gives (`GAINLIVES`). Only for a rule of parts. For others, see `award2` in `modifiers`. 0 or more. */
  gainLifeCount?: number;
  /** How many whole seconds the song gives, for a course against time (`GAINSECONDS`). 0 or more. */
  gainSeconds?: number;
  /** The length of the music of `song`. Not set for a rule, or if it is unknown. 0 or more. */
  readonly lengthSeconds?: number;
  /**
   * The charts of `song` that fit `difficulty` or the levels. There can be one for each steps type, and the game takes
   * the one for how the player stands. Empty for a rule, or if the song has none that fits.
   */
  readonly charts?: CourseEntryChart[];
} & (
  | {
      /** A song of the library. */
      song: SongPath;
    }
  | {
      /**
       * A rule that picks a song when the course starts.
       *
       * A short rule, for the chart that `difficulty` or the levels say. In capitals:
       * - `*`: a random song
       * - `In The Groove/*`: a random song of the pack with that folder
       * - `BEST3`, `WORST3`: the third in the order of most plays, or of fewest plays
       * - `GRADEBEST3`, `GRADEWORST3`: the third in the order of best grades, or of worst grades
       *
       * Or parts, `NAME=value`, with `:` between them. A song must fit all, and one is picked at random:
       * - `TITLE`, `ARTIST`, `GENRE`: exact text. `TITLE` can also be the folder of the song
       * - `GROUP`: the folder of the pack
       * - `DIFFICULTY`: `Beginner`, `Easy`, `Medium`, `Hard`, `Challenge` or `Edit`
       * - `METER`: the level. `BPMRANGE`: the tempo that the game shows. `DURATION`: the length in seconds.
       *   One number, or a range with `-`, such as `METER=8-9`
       * - `SORT`: `MostPlays`, `FewestPlays`, `TopGrades` or `LowestGrades`, and a place. `SORT=MostPlays,3`
       *   takes the third in that order, and not a random one
       *
       * All but the ranges and `SORT` can have several values with `,` between them, and one must fit. In a
       * text, write `\,` `\:` `\=` `\;` and `\#` for these characters.
       *
       * The orders count all players of the game together, and not who plays the course. The plays are those of all
       * charts of a song, also plays that were not passed. The grades are the best one of each chart.
       *
       * The game ignores a part with a wrong name, so `LEVEL=9` would fit all songs. Grooverr checks a new rule,
       * and gives an error that names what is wrong.
       *
       * Examples:
       * - A song of level 8 or 9 from a pack: `GROUP=In The Groove:METER=8-9`
       * - The song that was played least, from two packs:
       *   `GROUP=In The Groove,In The Groove 2:DIFFICULTY=Hard:SORT=FewestPlays,1`
       * - A song with a comma in its title: `TITLE=thank u\, next`
       * Not empty. Must be one line.
       */
      rule: string;
    }
  | {
      /**
       * Set in place of `song` if the library has no such song. The text from the file, such as
       * `In The Groove/Anubis`: the folder of the pack and that of the song, or only `Anubis`. The game skips
       * it. To get the song, search for it with ListReleases. Send it back as it is to keep it.
       * Not empty. Must be one line.
       */
      unresolvedSong: string;
    }
);

/** The cause of a problem. The comment says how to recover. New values can be added. What each means: /docs/ProblemReason. */
type ProblemReason =
  | "INVALID_FILE" | "STORAGE_FAILED" | "SITE_DOWN" | "SITE_BLOCKED" | "SITE_CHANGED" | "ARCHIVE_REFUSED"
  | "PLAYER_MISSING" | "UNEXPECTED" | "NOT_IN_ARCHIVE" | "SONGS_IGNORED" | "LINK_UNSUPPORTED" | "CONFLICT_COPY"
  | "SITE_PROFILE_MISSING" | "WRONG_DIRECTORY" | "STORAGE_LOW" | "STORAGE_NOT_KEPT" | "NOT_WRITABLE";

/** The slot of a chart in the game. */
type Difficulty =
  /** Also called Novice. */
  | "BEGINNER"
  /** Easy. */
  | "EASY"
  /** Medium. */
  | "MEDIUM"
  /** Hard. */
  | "HARD"
  /** Also called Expert. */
  | "CHALLENGE"
  /** An extra chart. A song can have many. */
  | "EDIT";

/** A chart that the entry can play. */
interface CourseEntryChart {
  /** The chart. */
  chart?: ChartPath;
  /** The game and the pads that it is for. */
  stepsType?: StepsType;
  /** The slot in the game. */
  difficulty?: Difficulty;
  /** The level in this song. 0 or more. */
  level?: number;
}

/**
 * The game and the pads that steps are for: `StepsType` upstream, and `#STEPSTYPE` in a simfile. It has
 * all types of StepMania, ITGmania and DeadSync. New ones can come.
 * What each means: /docs/StepsType.
 */
type StepsType =
  | "STEPS_TYPE_UNKNOWN" | "DANCE_SINGLE" | "DANCE_DOUBLE" | "DANCE_COUPLE" | "DANCE_ROUTINE" | "DANCE_SOLO"
  | "DANCE_THREEPANEL" | "PUMP_SINGLE" | "PUMP_DOUBLE" | "PUMP_COUPLE" | "PUMP_ROUTINE" | "PUMP_HALFDOUBLE"
  | "TECHNO_SINGLE4" | "TECHNO_SINGLE5" | "TECHNO_SINGLE8" | "TECHNO_DOUBLE4" | "TECHNO_DOUBLE5" | "TECHNO_DOUBLE8"
  | "LIGHTS_CABINET" | "KB7_SINGLE" | "EZ2_SINGLE" | "EZ2_DOUBLE" | "EZ2_REAL" | "PARA_SINGLE" | "DS3DDX_SINGLE"
  | "BM_SINGLE5" | "BM_VERSUS5" | "BM_DOUBLE5" | "BM_SINGLE7" | "BM_VERSUS7" | "BM_DOUBLE7" | "MANIAX_SINGLE"
  | "MANIAX_DOUBLE" | "PNM_FIVE" | "PNM_NINE" | "KICKBOX_HUMAN" | "KICKBOX_QUADARM" | "KICKBOX_INSECT"
  | "KICKBOX_ARACHNID";
```
