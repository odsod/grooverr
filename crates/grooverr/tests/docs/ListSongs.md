# ListSongs

`POST /grooverr.v1.SongService/ListSongs` with `ListSongsRequest`. Answers `ListSongsResponse`. Needs Member.

Finds songs, such as by title, artist, tempo, or the playlist that has them. Copies of a song in several packs
are listed as one.

Use `packs/-` as the parent to list the songs of all packs.

```ts
/** `packs/{pack_id}` */
type PackPath = string;
/** `packs/{pack_id}/songs/{song_id}` */
type SongPath = string;

/** The request of ListSongs. */
interface ListSongsRequest {
  /** The pack, or `packs/-` for all packs. */
  parent: PackPath;
  /** The most results in one answer. 50 if not set. A number above 1000 gives 1000. 0 or more. */
  maxPageSize?: number;
  /** From the last answer, to get the next page. */
  pageToken?: string;
  /**
   * Which songs to list, as a CEL expression.
   *
   * Supported:
   * - `search("words")`: all words are in the name, subtitle, artist, pack or genre, or in the
   *   `credit`, `description` or `chartName` of its steps, in any order. Capitals and accents do not
   *   count, and Latin letters find other scripts if the simfile has them. Each word can be written in all its spellings: `jpop`, `j-pop` and `j pop` are the same. Only the last word can be unfinished.
   *   Few songs say a genre.
   * - `has_step_artist("name")`: the `credit`, `description` or `chartName` of one of its charts has this text.
   *   Capitals and accents do not count. It finds text and not people, so it also finds another note with it.
   * - Text: `displayName`, `folderName`, `subtitle`, `artist`, `packDisplayName`, `genre`, `credit`, `origin`.
   *   With `==`, `!=`, `in`, `contains()` and `startsWith()`. Capitals count. `null` finds those that are not
   *   set.
   * - Path: `pack`. With `==`, `!=`, `in` and `startsWith()`.
   * - Numbers: `lengthSeconds`, `minBpm`, `maxBpm`, `playCount`, `audioBitrateKbps`. With `==`, `!=`, `<`, `<=`, `>` and `>=`.
   * - Time: `createTime`. As numbers, with `timestamp("2026-12-01T00:00:00Z")`.
   * - Name of a value: `syncMeasurement.state`. With `==`, `!=` and `in`, such as `syncMeasurement.state == "OUT_OF_SYNC"`.
   * - Name of the format of the music: `audioFormat`. With `==`, `!=` and `in`. `null` finds those without music.
   * - Name of the format of the simfile: `simfileFormat`. With `==`, `!=` and `in`.
   * - What was measured, as numbers: `syncMeasurement.biasSeconds` and `syncMeasurement.confidence`. Like the state, they find no song
   *   without a measurement.
   * - True or false: `hasLua`, `corrected`.
   * - Problems: `problems.size()` as a number, and `problems.exists(p, p.reason == "INVALID_FILE")`.
   * - Questions about what uses the song, each with a path. `-` in it means any:
   *   - `in_publication("publications/...")`: it has at least one chart of this publication.
   *   - `in_playlist("playlists/party-5e1c0b")`: it or a copy is on the playlist.
   *   - `in_playlist_of("players/me")`: it or a copy is on a playlist of the player.
   *   - `in_course("courses/-")`: the course names it. A song that a rule can pick does not count.
   *   - `favorited_by("players/me")`: the player has a heart on one of its charts, or on one of a copy. A heart on its pack
   *     does not count.
   *   - `played_by("players/me")`: the player has played one of its charts. ListCharts asks for each.
   * - Its steps: `steps.exists(s, ...)`, true if one of them fits all of it. In it: `s.stepsType` and
   *   `s.difficulty` with `==`, `!=` and `in`, and as numbers `s.level` and all numbers of `stats` of its chart, such as
   *   `s.stats.handShare`.
   *
   * Combine with `&&`, `||`, `!` and `( )`. Anything else is an error that names what is
   * supported.
   *
   * Examples:
   * - Songs with steps for four arrows: `steps.exists(s, s.stepsType == "DANCE_SINGLE")`
   * - With a chart for feet, up to level 9:
   *   `steps.exists(s, s.stepsType == "DANCE_SINGLE" && s.level <= 9 && s.stats.handShare <= 0.1)`
   * - On no playlist of a player and without a heart:
   *   `!in_playlist_of("players/-") && !favorited_by("players/-")`
   * - Songs that cannot be read: `problems.size() > 0`
   * - The same song with other steps: `displayName == "Get Lucky" && artist == "Daft Punk"`
   * - Not in some packs, such as those for keyboards: `!(pack in ["packs/finger-work-0a51bc"])`
   * - Songs whose steps are not in time with the music: `syncMeasurement.state == "OUT_OF_SYNC"`
   * - Songs that probably have ITG sync:
   *   `syncMeasurement.state == "OUT_OF_SYNC" && syncMeasurement.biasSeconds >= 0.005 && syncMeasurement.biasSeconds <= 0.013`
   * - Songs whose music is an MP3: `audioFormat == "MP3"`
   * - Those that can sound poor: `audioFormat == "MP3" && audioBitrateKbps < 128`
   * - Songs that only an old game can read, and ConvertSong can help: `simfileFormat == "DWI"`
   * - Songs that Grooverr corrected: `corrected`
   * - Of one kind of music, by any of its names: `search("j-pop") || search("anime")`
   * - Songs with a chart of a pack of the catalogue: `in_publication("publications/lantern-nights")`
   */
  filter?: string;
  /** Fields to sort by, such as `-createTime`. `random` stays the same on all pages. If not set, the best match of `search()`, and then by `displayName`. Must be names with `,` between them, and `-` before one for the highest first: `displayName`, `artist`, `packDisplayName`, `lengthSeconds`, `minBpm`, `maxBpm`, `createTime`, `playCount`, `audioBitrateKbps`, or only `random`. */
  orderBy?: string;
  /** List each copy of a song by itself. */
  includeCopies?: boolean;
}

/** The answer of ListSongs. */
interface ListSongsResponse {
  /** One page of results. At most 1000 items. */
  results?: Song[];
  /** For the next page. Empty on the last page. */
  nextPageToken?: string;
  /** How many there are on all pages. 0 or more. */
  totalSize?: number;
}

/**
 * One piece of music with its steps: a folder in a pack, with a simfile, music and images. It comes and goes with
 * its pack, or alone if a site offers it so.
 *
 * Use it to find music, by title, artist, tempo or length. What a player dances is one of its charts, so to find
 * something at a level, use ListCharts. Playlists and courses are made of songs.
 *
 * The same song can be in several packs. Each is a Song of its own, and `copySongs` has the others.
 *
 * The files say all about it. `syncMeasurement` says if the steps are in time with the music, and has the offset that Grooverr suggests. To correct the sync,
 * write `offsetSeconds` with UpdateSong; RestoreSong brings the original back. Grooverr keeps the original of every file that it
 * changes.
 * `maxBpm` must not be lower than `minBpm`.
 */
interface Song {
  /** The ID is made from the name of the folder, such as `get-lucky-c86adc`. */
  readonly path?: SongPath;
  /** When it came into the library. */
  readonly createTime?: string;
  /** When its files last changed. */
  readonly updateTime?: string;
  /** The title, as written by the maker. */
  readonly displayName?: string;
  /**
   * What is wrong with the simfile, such as `INVALID_FILE`. That is also so if there is only a `.dwi` or `.sma`, which
   * DeadSync does not read. ConvertSong can make an `.sm` of a `.dwi`. If it cannot, the message says why. Empty if nothing is.
   */
  readonly problems?: Problem[];
  /**
   * The name of its folder in the folder of the pack, exactly as on disk. Playlists of the game use
   * it.
   */
  readonly folderName?: string;
  /** The subtitle. It often tells two versions of a song apart. */
  readonly subtitle?: string;
  /** The artist. */
  readonly artist?: string;
  /** The title in Latin letters, if the simfile has it (`TITLETRANSLIT`). */
  readonly translitTitle?: string;
  /** The subtitle in Latin letters, if the simfile has it (`SUBTITLETRANSLIT`). */
  readonly translitSubtitle?: string;
  /** The artist in Latin letters, if the simfile has it (`ARTISTTRANSLIT`). */
  readonly translitArtist?: string;
  /** The genre, as in the simfile (`GENRE`): free text. Many songs have none. */
  readonly genre?: string;
  /**
   * Who made the simfile, as in it (`CREDIT` of the song): free text. Each chart can have its own `credit`, see
   * ListCharts.
   */
  readonly credit?: string;
  /**
   * Where the song comes from, as in the simfile (`ORIGIN` in an `.ssc`): free text, such as the game it was made
   * for. For the page on the web, see `pageUrl`.
   */
  readonly origin?: string;
  /** Its pack. */
  readonly pack?: PackPath;
  /** The name of its pack. */
  readonly packDisplayName?: string;
  /** The length of the music. This and the tempo are not set if the song cannot be read, see `problems`. 0 or more. */
  readonly lengthSeconds?: number;
  /** The lowest tempo, in beats per minute. 0 or more. */
  readonly minBpm?: number;
  /** The highest tempo, in beats per minute. 0 or more. */
  readonly maxBpm?: number;
  /**
   * The tempo that the game shows, as in the simfile (`DISPLAYBPM`): one number such as `150`, two such as
   * `75:150`, or `*` for changing numbers. Not set if the simfile does not say; then the game shows `minBpm` and
   * `maxBpm`.
   */
  readonly displayBpm?: string;
  /**
   * `OFFSET` as in the simfile: 0.5 means that the first beat is half a second before the music, and -0.5 that it is
   * half a second into it. Lower it, and the steps come later in the music. UpdateSong writes it to the simfile, to 1 ms. If charts have
   * offsets of their own, those move by the same amount. Clear it with UpdateSong to go back to what the maker wrote.
   */
  offsetSeconds?: number;
  /**
   * It has effects written in Lua: a small program in the folder of the song that runs while it is played. The simfile
   * names it in `BGCHANGES`, `FGCHANGES` or `BACKGROUND`. It can show pictures and text, and move, turn or hide the
   * arrows, so the song can be much harder to read than its level says. DeadSync can show only some of these effects.
   */
  readonly hasLua?: boolean;
  /** The same song in other packs: songs that share at least one chart. No duplicates. */
  readonly copySongs?: SongPath[];
  /**
   * What Grooverr measured from the music, and the offset that it suggests. Not set if the song is not measured yet. If
   * `syncMeasurementEnabled` of the library is off, what was measured before stays.
   */
  readonly syncMeasurement?: SongSyncMeasurement;
  /** Grooverr changed a simfile of it and has the original, or made its `.sm` of a `.dwi`. RestoreSong can go back. */
  readonly corrected?: boolean;
  /** The page on the web where it came from, if Grooverr downloaded it. Must start with `http://` or `https://`. */
  readonly pageUrl?: string;
  /** The address of the banner, as a path on this server. Not set if the song has none. Starts with "/". */
  readonly bannerUrl?: string;
  /** The address of the background, as a path on this server. Not set if the song has none. Starts with "/". */
  readonly backgroundUrl?: string;
  /**
   * The address of the CD title, a small logo of who made the simfile, as a path on this server. Not set if the
   * song has none.
   * Starts with "/".
   */
  readonly cdtitleUrl?: string;
  /** The address of the jacket, a square cover, as a path on this server. Not set if the song has none. Starts with "/". */
  readonly jacketUrl?: string;
  /**
   * How often its charts were played, by all players of this server together. Also plays that were not passed, and those of
   * the same charts in other songs. The plays of a course do not count.
   * 0 or more.
   */
  readonly playCount?: number;
  /**
   * The format of the music, from the content of the file and not from its name. DeadSync goes by the name, so it cannot play an MP3 that is named
   * `.ogg`. Not set if the song has no music, or cannot be read.
   */
  readonly audioFormat?: SongAudioFormat;
  /**
   * How many kilobits each second of the music takes on average: the size of the file, without the tags before an MP3, and its length. Compare it only
   * within one `audioFormat`: Ogg Vorbis sounds better than MP3 with the same number. A high one does not prove good sound, because a poor file can be
   * saved again with more. Not set if DeadSync cannot read the length.
   * 0 or more.
   */
  readonly audioBitrateKbps?: number;
  /**
   * The format of the simfile that is read, by the name of the file, as DeadSync does it. The folder can have others too: an `.ssc` counts before an
   * `.sm`, and both before a `.dwi` or `.sma`. Always set, also if the simfile cannot be read.
   */
  readonly simfileFormat?: SongSimfileFormat;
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

/**
 * How far the steps are from the sound, measured with `null-or-die`, as DeadSync does. It is advice: the kind of sound can move
 * it by some ms. Many songs of a pack that agree say more than one.
 * `state`, `offsetSeconds`, `biasSeconds` and `confidence` are set if `problems` is empty, and only then.
 */
interface SongSyncMeasurement {
  /** What the numbers below mean. Not set if there are `problems`. */
  readonly state?: SongSyncMeasurementState;
  /** Why the song cannot be measured, such as `INVALID_FILE` if its music cannot be read. Empty if it was measured. */
  problems?: Problem[];
  /** The suggestion: the `offsetSeconds` of the song that puts the steps on the sound, to 1 ms. Not set if there are `problems`. */
  offsetSeconds?: number;
  /**
   * How long the steps are before the sound now, in seconds. Near 0.009 is ITG sync, near 0 is right, and below 0 the steps are
   * after the sound. Not set if there are `problems`.
   */
  biasSeconds?: number;
  /**
   * How clear the result is, from 0 to 1. A high number does not mean that the suggestion is right. Not
   * set if there are `problems`.
   * 0 to 1.
   */
  confidence?: number;
}

/** How music is stored in a file: the formats that DeadSync plays. */
type SongAudioFormat =
  /** There is a file, but it has none of these formats, or it cannot be opened. */
  | "AUDIO_FORMAT_UNKNOWN"
  /** Ogg with Vorbis, the usual one. Each game plays it. */
  | "OGG_VORBIS"
  /** MP3. */
  | "MP3"
  /** WAV, which is not compressed. */
  | "WAV"
  /** FLAC, alone or in Ogg. */
  | "FLAC"
  /** Ogg with Opus. */
  | "OPUS";

/** How steps are stored in a file. */
type SongSimfileFormat =
  /** `.ssc`, the newest one, of StepMania 5. */
  | "SSC"
  /** `.sm`, of StepMania. Also one that Grooverr made of a `.dwi`. */
  | "SM"
  /** `.dwi`, of Dance With Intensity. DeadSync does not read it, but ConvertSong can make an `.sm` of it. */
  | "DWI"
  /** `.sma`, of StepMania AMX. DeadSync does not read it, and Grooverr cannot convert it. */
  | "SMA";

/** The cause of a problem. The comment says how to recover. New values can be added. What each means: /docs/ProblemReason. */
type ProblemReason =
  | "INVALID_FILE" | "STORAGE_FAILED" | "SITE_DOWN" | "SITE_BLOCKED" | "SITE_CHANGED" | "ARCHIVE_REFUSED"
  | "PLAYER_MISSING" | "UNEXPECTED" | "NOT_IN_ARCHIVE" | "SONGS_IGNORED" | "LINK_UNSUPPORTED" | "CONFLICT_COPY"
  | "SITE_PROFILE_MISSING" | "WRONG_DIRECTORY" | "STORAGE_LOW" | "STORAGE_NOT_KEPT" | "NOT_WRITABLE";

/** If the steps are in time with the music. */
type SongSyncMeasurementState =
  /** The steps are at most 4 ms from the sound. */
  | "IN_SYNC"
  /** The steps are more than 4 ms before or after the sound. `offsetSeconds` corrects it. */
  | "OUT_OF_SYNC"
  /** The numbers are not sure enough, so a person must listen: the `confidence` is below 0.8. */
  | "UNCERTAIN";
```
