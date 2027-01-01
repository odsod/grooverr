# Song

Used by: [BatchCorrectSongSyncs](/docs/BatchCorrectSongSyncs), [BatchRestoreSongs](/docs/BatchRestoreSongs), [ConvertSong](/docs/ConvertSong), [CorrectSongSync](/docs/CorrectSongSync), [GetSong](/docs/GetSong), [ListSongs](/docs/ListSongs), [RestoreSong](/docs/RestoreSong)

```ts
/** `packs/{pack_id}/songs/{song_id}` */
type SongPath = string;
/** `packs/{pack_id}` */
type PackPath = string;

/**
 * One piece of music with its steps: a folder in a pack, with a simfile, music and images. It comes and goes with
 * its pack, or alone if an indexer offers it so.
 *
 * Use it to find music, by title, artist, tempo or length. What a player dances is one of its charts, so to find
 * something at a level, use ListCharts. Playlists and courses are made of songs.
 *
 * The same song can be in several packs. Each is a Song of its own, and `copySongs` has the others.
 *
 * The files say all about it. `sync` is what Grooverr uses: a corrected sync gives `NULL_SYNC`, else `Pack.ini`, else the
 * indexer, else `SYNC_UNKNOWN`. To correct ITG sync, use CorrectSongSync; RestoreSong brings it back. Grooverr keeps
 * the original of every file that it changes.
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
   * half a second into it. CorrectSongSync and CorrectPackSync change it by 9 ms in the file.
   */
  readonly offsetSeconds?: number;
  /**
   * It has effects written in Lua: a small program in the folder of the song that runs while it is played. The simfile
   * names it in `BGCHANGES`, `FGCHANGES` or `BACKGROUND`. It can show pictures and text, and move, turn or hide the
   * arrows, so the song can be much harder to read than its level says. DeadSync can show only some of these effects.
   */
  readonly hasLua?: boolean;
  /** The same song in other packs: songs that share at least one chart. No duplicates. */
  readonly copySongs?: SongPath[];
  /**
   * The sync that Grooverr uses: corrected gives `NULL_SYNC`, else `Pack.ini`, else the indexer, else
   * `SYNC_UNKNOWN`.
   */
  readonly sync?: Sync;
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
}

/**
 * Something that is wrong with a resource, or with what Grooverr needs, such as a disk. It stays until the
 * cause is corrected, and is then gone. For what is wrong with a call, see `ErrorReason`.
 *
 * If it makes a call fail, the error has the reason `BLOCKED_BY_PROBLEM`, and this message in its details.
 * `INVALID_FILE` and `CONFLICT_COPY` have a `file`, `STORAGE_FAILED`, `SONGS_IGNORED` and `WRONG_DIRECTORY` have a `directory`, and others have none.
 */
interface Problem {
  /** The cause. */
  reason?: ProblemReason;
  /** What is wrong, for a person, with the name of the folder or file. */
  message?: string;
  /** For `INVALID_FILE` and `CONFLICT_COPY`: the full path of the file on the server. Not empty. */
  file?: string;
  /** For `STORAGE_FAILED`, `SONGS_IGNORED` and `WRONG_DIRECTORY`: the full path of the directory on the server. Not empty. */
  directory?: string;
}

/** How the notes of a song line up with its music. */
type Sync =
  /** Nobody has said. The song stays as it is. */
  | "SYNC_UNKNOWN"
  /** Exact, as in StepMania: `NULL` in `Pack.ini`. */
  | "NULL_SYNC"
  /** 9 ms late, as in In The Groove: `ITG` in `Pack.ini`. */
  | "ITG_SYNC";

/** The cause of a problem. The comment says how to recover. New values can be added. What each means: /docs/ProblemReason. */
type ProblemReason =
  | "INVALID_FILE" | "STORAGE_FAILED" | "SITE_DOWN" | "INDEXER_BLOCKED" | "INDEXER_CHANGED" | "ARCHIVE_REFUSED"
  | "PLAYER_MISSING" | "UNEXPECTED" | "NOT_IN_ARCHIVE" | "SONGS_IGNORED" | "LINK_UNSUPPORTED" | "CONFLICT_COPY"
  | "INDEXER_PLAYER_MISSING" | "WRONG_DIRECTORY";
```
