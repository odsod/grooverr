# ListSongs

`POST /grooverr.v1.SongService/ListSongs` with `ListSongsRequest`. Answers `ListSongsResponse`. Needs Member.

Finds songs, such as by title, artist, tempo, or the playlist or projection that has them. Copies of a song in
several packs are listed as one.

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
   * - `search("words")`: all words are in the name, subtitle, artist or pack, or in the
   *   `credit`, `description` or `chartName` of its steps, in any order. Capitals and accents do not
   *   count, and Latin letters find other scripts if the simfile has them.
   * - `has_step_artist("name")`: the `credit`, `description` or `chartName` of one of its charts has this text.
   *   Capitals and accents do not count. It finds text and not people, so it also finds another note with it.
   * - Text: `displayName`, `folderName`, `subtitle`, `artist`, `packDisplayName`, `genre`, `credit`, `origin`.
   *   With `==`, `!=`, `in`, `contains()` and `startsWith()`. Capitals count. `null` finds those that are not
   *   set.
   * - Path: `pack`. With `==`, `!=`, `in` and `startsWith()`.
   * - Numbers: `lengthSeconds`, `minBpm`, `maxBpm`. With `==`, `!=`, `<`, `<=`, `>` and `>=`.
   * - Time: `createTime`. As numbers, with `timestamp("2026-12-01T00:00:00Z")`.
   * - Names of values: `sync`, `syncReason`, `syncChoice`. With `==`, `!=` and `in`, such as
   *   `sync == "ITG_SYNC"`. `syncChoice == null` finds songs without a choice.
   * - True or false: `hasLua`.
   * - Problems: `problems.size()` as a number, and `problems.exists(p, p.reason == "INVALID_FILE")`.
   * - Questions about what uses the song, each with a path. `-` in it means any:
   *   - `in_projection("projections/arcade")`: its folder is in the projection.
   *   - `in_library("libraries/packs-4f1c22")`: its files are in the library.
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
   * - In a projection, but on no playlist of a player and without a heart:
   *   `in_projection("projections/arcade") && !in_playlist_of("players/-") && !favorited_by("players/-")`
   * - Songs that cannot be read: `problems.size() > 0`
   * - The same song with other steps: `displayName == "Get Lucky" && artist == "Daft Punk"`
   * - Not in some packs, such as those for keyboards: `!(pack in ["packs/finger-work-0a51bc"])`
   * - Songs with a sync that nobody knows: `sync == "SYNC_UNKNOWN"`
   */
  filter?: string;
  /** Fields to sort by, such as `-createTime`. `random` stays the same on all pages. By `displayName` if not set. Must be names with `,` between them, and `-` before one for the highest first: `displayName`, `artist`, `packDisplayName`, `lengthSeconds`, `minBpm`, `maxBpm`, `createTime`, or only `random`. */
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
 * its pack, or alone if an indexer offers it so.
 *
 * Use it to find music, by title, artist, tempo or length. What a player dances is one of its charts, so to find
 * something at a level, use ListCharts. Playlists, courses and projections are made of songs.
 *
 * The same song can be in several packs. Each is a Song of its own, and `copySongs` has the others.
 *
 * The files say all about it but the sync, which is often not in them. `sync` is what Grooverr uses, and
 * `syncReason` says how it is known. If it is wrong, choose another with UpdateSong.
 * `maxBpm` must not be lower than `minBpm`.
 */
interface Song {
  /** The ID is made from the name of the folder, such as `get-lucky-c86adc`. */
  readonly path?: SongPath;
  /** When it came into the catalog. */
  readonly createTime?: string;
  /** When its files last changed, or a user chose its sync. */
  readonly updateTime?: string;
  /** The title, as written by the maker. */
  readonly displayName?: string;
  /**
   * What is wrong with the simfile, such as `INVALID_FILE`. That is also so if there is only a `.dwi` or `.sma`, which
   * DeadSync does not read. Empty if nothing is.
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
   * half a second into it. A change of the sync does not change it here.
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
  /** The sync that Grooverr uses. */
  readonly sync?: Sync;
  /** How we know the sync. */
  readonly syncReason?: SongSyncReason;
  /** The sync that a user chose for this song. Not set if nobody has. Must be `NULL_SYNC` or `ITG_SYNC`. If there is none, leave it out. */
  syncChoice?: Sync;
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
}

/**
 * Something that is wrong with a resource, or with what Grooverr needs, such as a disk. It stays until the
 * cause is corrected, and is then gone. For what is wrong with a call, see `ErrorReason`.
 *
 * If it makes a call fail, the error has the reason `BLOCKED_BY_PROBLEM`, and this message in its details.
 * `INVALID_FILE` has a `file`, `ORIGINAL_MISSING`, `STORAGE_FAILED` and `SONGS_IGNORED` a `folder`, `UNRESOLVED_FILTER` a `missingResource`, and others have none.
 */
interface Problem {
  /** The cause. */
  reason?: ProblemReason;
  /** What is wrong, for a person, with the name of the folder or file. */
  message?: string;
  /** For `INVALID_FILE`: the full path of the file on the server. Not empty. */
  file?: string;
  /** For `ORIGINAL_MISSING`, `STORAGE_FAILED` and `SONGS_IGNORED`: the full path of the folder on the server. Not empty. */
  folder?: string;
  /** For `UNRESOLVED_FILTER`: the path in the filter that is gone, such as `playlists/party-5e1c0b`. Not empty. */
  missingResource?: string;
}

/** How the notes of a song line up with its music. */
type Sync =
  /** Nobody has said. The song stays as it is. */
  | "SYNC_UNKNOWN"
  /** Exact, as in StepMania: `NULL` in `Pack.ini`. */
  | "NULL_SYNC"
  /** 9 ms late, as in In The Groove: `ITG` in `Pack.ini`. */
  | "ITG_SYNC";

/** How we know the sync. */
type SongSyncReason =
  /** Nobody has said, so the sync is `SYNC_UNKNOWN`. */
  | "SYNC_REASON_UNKNOWN"
  /** A user chose it, for the song or the pack. */
  | "USER"
  /** `Pack.ini` says it. */
  | "PACK"
  /** The indexer that it came from says it. */
  | "INDEXER";

/** The cause of a problem. The comment says how to recover. New values can be added. What each means: /docs/ProblemReason. */
type ProblemReason =
  | "INVALID_FILE" | "UNRESOLVED_FILTER" | "ORIGINAL_MISSING" | "STORAGE_FAILED" | "SITE_DOWN" | "INDEXER_NEEDS_COOKIE"
  | "INDEXER_CHANGED" | "ARCHIVE_REFUSED" | "PLAYER_MISSING" | "UNEXPECTED" | "NO_ARCHIVE" | "NOT_IN_ARCHIVE"
  | "SONGS_IGNORED";
```
