# Song

Used by: [BatchRestoreSongs](/docs/BatchRestoreSongs), [BatchUpdateSongs](/docs/BatchUpdateSongs), [ConvertSong](/docs/ConvertSong), [GetSong](/docs/GetSong), [ListSongs](/docs/ListSongs), [RestoreSong](/docs/RestoreSong), [UpdateSong](/docs/UpdateSong)

```ts
/** `packs/{pack_id}/songs/{song_id}` */
type SongPath = string;
/** `packs/{pack_id}` */
type PackPath = string;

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
