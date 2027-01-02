-- The index tables: what the files say, made for search (ADR-0021). To change them, edit this file: they are dropped and
-- filled again (ADR-0026).
--
-- A `path` is the full path of the API. The `id` is only for joins, and is another one after the index is made again.
-- `problems`, `chart.stats`, `course.levels` and `play.judgments` are JSON of our messages. Files are relative to the
-- directory of their song folder, or to the folder of the courses of their game.

-- What is wrong with the server itself. Whoever finds it sets it, and clears it when it is gone.
CREATE TABLE server_problem (
  key TEXT NOT NULL PRIMARY KEY,
  -- A JSON list of `Problem`.
  problems TEXT NOT NULL
) STRICT, WITHOUT ROWID;

-- How each song folder is. It has a row from its first refresh on.
CREATE TABLE song_folder_state (
  song_folder TEXT NOT NULL PRIMARY KEY,
  state TEXT NOT NULL,
  -- A client asked for a refresh, and none has started since.
  must_refresh INTEGER NOT NULL DEFAULT 0,
  problems TEXT NOT NULL DEFAULT '[]',
  -- Not set until the first look at it.
  writable INTEGER,
  pending_song_count INTEGER NOT NULL DEFAULT 0,
  -- Not set until all of it was read once. Until then, nothing counts as gone.
  refresh_time TEXT
) STRICT, WITHOUT ROWID;

-- How each game is. It has a row from its first reading on.
CREATE TABLE game_state (
  game TEXT NOT NULL PRIMARY KEY,
  problems TEXT NOT NULL,
  writable INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TABLE pack (
  id INTEGER PRIMARY KEY,
  path TEXT NOT NULL UNIQUE,
  song_folder TEXT NOT NULL,
  folder_name TEXT NOT NULL,
  -- If several song folders have a pack with this folder name, it is the one of the first. A playlist, a course or a heart means
  -- that one. `song_folder::settle` writes it.
  is_first INTEGER NOT NULL DEFAULT 1,
  place TEXT NOT NULL,
  folder_time TEXT NOT NULL,
  -- What `Pack.ini` and the folders say.
  display_name TEXT NOT NULL,
  -- The name without capitals and accents, for publication lookups.
  folded_name TEXT NOT NULL,
  -- The slug of the name, for publications and events.
  slug TEXT NOT NULL,
  translit_title TEXT,
  sort_title TEXT,
  series_folder_name TEXT,
  -- The path of the series.
  series TEXT,
  -- Without the number, which is in `series_position`.
  series_display_name TEXT,
  series_position INTEGER,
  year INTEGER,
  -- The sync that `Pack.ini` states.
  sync TEXT NOT NULL,
  -- If Grooverr changed `Pack.ini`, and has the original.
  corrected INTEGER NOT NULL DEFAULT 0,
  incomplete INTEGER,
  page_url TEXT,
  release TEXT,
  banner TEXT,
  background TEXT,
  -- Of all files in its folder. Not set if it cannot be read.
  size_bytes INTEGER,
  problems TEXT NOT NULL DEFAULT '[]',
  create_time TEXT NOT NULL,
  update_time TEXT NOT NULL,
  -- In this order, because the origin of a pack is looked up by its folder name.
  UNIQUE (folder_name, song_folder)
) STRICT;

CREATE INDEX pack_folder_name ON pack (folder_name COLLATE NOCASE);
CREATE INDEX pack_series ON pack (series);
CREATE INDEX pack_folded_name ON pack (folded_name);
CREATE INDEX pack_slug ON pack (slug);

CREATE TABLE song (
  id INTEGER PRIMARY KEY,
  path TEXT NOT NULL UNIQUE,
  pack INTEGER NOT NULL REFERENCES pack (id) ON DELETE CASCADE,
  pack_folder TEXT NOT NULL,
  folder_name TEXT NOT NULL,
  place TEXT NOT NULL,
  -- If these are the same as on disk, the song is not read again.
  simfile TEXT NOT NULL,
  simfile_format TEXT NOT NULL GENERATED ALWAYS AS (
    CASE
      WHEN simfile LIKE '%.ssc' THEN 'SSC'
      WHEN simfile LIKE '%.sm' THEN 'SM'
      WHEN simfile LIKE '%.dwi' THEN 'DWI'
      WHEN simfile LIKE '%.sma' THEN 'SMA'
    END
  ),
  simfile_size INTEGER NOT NULL,
  simfile_time TEXT NOT NULL,
  folder_time TEXT NOT NULL,
  display_name TEXT,
  subtitle TEXT,
  artist TEXT,
  translit_title TEXT,
  translit_subtitle TEXT,
  translit_artist TEXT,
  genre TEXT,
  credit TEXT,
  origin TEXT,
  length_seconds INTEGER,
  min_bpm REAL,
  max_bpm REAL,
  display_bpm TEXT,
  offset_seconds REAL,
  -- A `SyncMeasurement` as JSON, made from the lasting table, the offset and the limits of
  -- each state. If those limits change, change this file too, so that old songs get the new state. Not set until the song is measured.
  sync_measurement TEXT,
  has_lua INTEGER,
  -- If Grooverr changed a simfile of this song, and has the original.
  corrected INTEGER NOT NULL DEFAULT 0,
  -- If an original of the simfile is kept.
  original INTEGER NOT NULL DEFAULT 0,
  page_url TEXT,
  problems TEXT NOT NULL DEFAULT '[]',
  music TEXT,
  audio_format TEXT,
  audio_bitrate_kbps INTEGER,
  banner TEXT,
  background TEXT,
  cdtitle TEXT,
  jacket TEXT,
  sample_start_seconds REAL,
  sample_length_seconds REAL,
  -- A JSON list with the names of the videos in `place` that the song can do without (ADR-0056), and their size.
  videos TEXT NOT NULL,
  video_bytes INTEGER NOT NULL,
  -- The same number for all copies of a song (ADR-0020). `song::settle` writes it.
  copies INTEGER NOT NULL,
  create_time TEXT NOT NULL,
  update_time TEXT NOT NULL
) STRICT;

CREATE INDEX song_pack ON song (pack);
CREATE INDEX song_copies ON song (copies);
CREATE INDEX song_not_measured ON song (id) WHERE sync_measurement IS NULL;
-- Playlists and courses name a song without regard to capitals.
CREATE INDEX song_folder_name ON song (folder_name COLLATE NOCASE, pack_folder COLLATE NOCASE);

CREATE TABLE chart (
  id INTEGER PRIMARY KEY,
  path TEXT NOT NULL UNIQUE,
  -- Its first steps, those with the lowest level. Lists, favorites and plays show these. `chart::settle` writes them. This is
  -- no reference, because the song can go while others have the chart.
  song INTEGER NOT NULL,
  level INTEGER NOT NULL,
  steps_type TEXT NOT NULL,
  simfile_steps_type TEXT,
  min_bpm REAL,
  max_bpm REAL,
  -- Not set for a chart that DeadSync cannot play.
  stats TEXT,
  create_time TEXT NOT NULL
) STRICT;

CREATE INDEX chart_song ON chart (song);

CREATE TABLE steps (
  song INTEGER NOT NULL REFERENCES song (id) ON DELETE CASCADE,
  -- The place in the simfile. A song can have the same chart two times.
  position INTEGER NOT NULL,
  chart INTEGER NOT NULL REFERENCES chart (id) ON DELETE CASCADE,
  difficulty TEXT NOT NULL,
  level INTEGER NOT NULL,
  credit TEXT,
  description TEXT,
  chart_name TEXT,
  display_bpm TEXT,
  has_attacks INTEGER NOT NULL,
  -- Credit, description and chart name, without capitals and accents, for `has_step_artist()`.
  artist_text TEXT NOT NULL,
  PRIMARY KEY (song, position)
) STRICT, WITHOUT ROWID;

CREATE INDEX steps_chart ON steps (chart);

-- For `search()`, each with `spellings()` (ADR-0055). The `rowid` is the `id` of the song.
CREATE VIRTUAL TABLE song_text USING fts5 (
  titles,
  artists,
  pack,
  step_artists,
  genre,
  tokenize = 'unicode61 remove_diacritics 2'
);

CREATE TABLE course (
  id INTEGER PRIMARY KEY,
  path TEXT NOT NULL UNIQUE,
  game TEXT NOT NULL,
  -- If these are the same as on disk, the file is not read again.
  file TEXT NOT NULL,
  file_size INTEGER NOT NULL,
  file_time TEXT NOT NULL,
  etag TEXT NOT NULL,
  display_name TEXT,
  translit_title TEXT,
  scripter TEXT,
  description TEXT,
  levels TEXT NOT NULL DEFAULT '[]',
  -- Not set for a course with a life bar.
  life_count INTEGER,
  endless INTEGER NOT NULL,
  problems TEXT NOT NULL DEFAULT '[]',
  banner TEXT,
  background TEXT,
  update_time TEXT NOT NULL,
  UNIQUE (game, file)
) STRICT;

-- The names under which the games keep the scores of a course: one for each folder of the courses, as a game sees it.
CREATE TABLE course_hash (
  hash TEXT NOT NULL PRIMARY KEY,
  course INTEGER NOT NULL REFERENCES course (id) ON DELETE CASCADE
) STRICT, WITHOUT ROWID;

CREATE INDEX course_hash_course ON course_hash (course);

CREATE TABLE course_entry (
  course INTEGER NOT NULL REFERENCES course (id) ON DELETE CASCADE,
  position INTEGER NOT NULL,
  -- A song by its folders, a rule that picks one, or the text that we cannot read. The song can be missing.
  pack_folder TEXT COLLATE NOCASE,
  song_folder TEXT COLLATE NOCASE,
  rule TEXT,
  unresolved TEXT,
  difficulty TEXT,
  min_level INTEGER,
  max_level INTEGER,
  modifiers TEXT,
  gain_life_count INTEGER,
  gain_seconds INTEGER,
  PRIMARY KEY (course, position)
) STRICT, WITHOUT ROWID;

-- Each player is made from their profiles. `player::settle` writes it.
CREATE TABLE player (
  id INTEGER PRIMARY KEY,
  path TEXT NOT NULL UNIQUE,
  display_name TEXT NOT NULL,
  initials TEXT,
  update_time TEXT NOT NULL
) STRICT;

CREATE TABLE game_profile (
  id INTEGER PRIMARY KEY,
  path TEXT NOT NULL UNIQUE,
  game TEXT NOT NULL,
  player INTEGER NOT NULL REFERENCES player (id),
  folder TEXT NOT NULL UNIQUE,
  file_time TEXT NOT NULL,
  display_name TEXT NOT NULL,
  initials TEXT,
  writable INTEGER NOT NULL,
  problems TEXT NOT NULL DEFAULT '[]'
) STRICT;

CREATE INDEX game_profile_player ON game_profile (player);

-- The hearts in the files of each profile.
CREATE TABLE profile_favorite (
  profile INTEGER NOT NULL REFERENCES game_profile (id) ON DELETE CASCADE,
  type TEXT NOT NULL,
  -- The hash of the chart, or the name of the pack or series without its number. It can be missing.
  target TEXT NOT NULL,
  -- The last part of the path of the heart.
  name TEXT NOT NULL,
  PRIMARY KEY (profile, type, target)
) STRICT, WITHOUT ROWID;

-- A player has a heart if one of their profiles has it.
CREATE VIEW favorite AS
SELECT DISTINCT game_profile.player, type, target, player.path || '/favorites/' || name AS path
FROM profile_favorite
  JOIN game_profile ON game_profile.id = profile_favorite.profile
  JOIN player ON player.id = game_profile.player;

CREATE TABLE playlist (
  id INTEGER PRIMARY KEY,
  path TEXT NOT NULL UNIQUE,
  game TEXT NOT NULL,
  -- Not set for a playlist for everybody.
  profile INTEGER REFERENCES game_profile (id) ON DELETE CASCADE,
  display_name TEXT NOT NULL,
  file TEXT NOT NULL UNIQUE,
  file_time TEXT NOT NULL,
  etag TEXT NOT NULL,
  update_time TEXT NOT NULL
) STRICT;

CREATE INDEX playlist_profile ON playlist (profile);

CREATE TABLE playlist_entry (
  playlist INTEGER NOT NULL REFERENCES playlist (id) ON DELETE CASCADE,
  position INTEGER NOT NULL,
  -- Either the name of a section, or the line of a song.
  section TEXT,
  line TEXT,
  -- The folders in the line, if it has them. The song can be missing.
  pack_folder TEXT COLLATE NOCASE,
  song_folder TEXT COLLATE NOCASE,
  PRIMARY KEY (playlist, position)
) STRICT, WITHOUT ROWID;

CREATE INDEX playlist_entry_song ON playlist_entry (pack_folder, song_folder);

-- The songs that a playlist means: of several song folders with the same pack, those of the first.
CREATE VIEW playlist_song AS
SELECT entry.playlist, song.id AS song, song.copies
FROM playlist_entry entry
  JOIN song ON entry.song_folder = song.folder_name AND entry.pack_folder = song.pack_folder
  JOIN pack ON pack.id = song.pack AND pack.is_first;

-- The same for a course. An entry can name no pack.
CREATE VIEW course_song AS
SELECT entry.course, song.id AS song
FROM course_entry entry
  JOIN song ON entry.song_folder = song.folder_name
    AND (entry.pack_folder IS NULL OR entry.pack_folder = song.pack_folder)
  JOIN pack ON pack.id = song.pack AND pack.is_first;

-- What the score files say. The plays are made from them and from the plays on sites (ADR-0048).
CREATE TABLE score_file (
  id INTEGER PRIMARY KEY,
  profile INTEGER NOT NULL REFERENCES game_profile (id) ON DELETE CASCADE,
  type TEXT NOT NULL,
  -- The hash of the chart or course.
  hash TEXT NOT NULL,
  play_time TEXT NOT NULL,
  score_percent REAL,
  ex_score_percent REAL,
  hard_ex_score_percent REAL,
  grade TEXT,
  passed INTEGER NOT NULL,
  fail_offset_seconds REAL,
  music_rate REAL,
  judgments TEXT,
  UNIQUE (profile, hash, play_time)
) STRICT;

-- The charts and courses whose plays must be made again, because a record of them changed.
CREATE TABLE changed_chart (
  -- The path of the player, who can be missing.
  player TEXT NOT NULL,
  hash TEXT NOT NULL,
  PRIMARY KEY (player, hash)
) STRICT, WITHOUT ROWID;

-- One dance each, made from all records of it.
CREATE TABLE play (
  id INTEGER PRIMARY KEY,
  path TEXT NOT NULL UNIQUE,
  player INTEGER NOT NULL REFERENCES player (id) ON DELETE CASCADE,
  type TEXT NOT NULL,
  -- The hash of the chart or course. It can be missing.
  hash TEXT NOT NULL,
  -- From the file. Not set if only a site has the play.
  play_time TEXT,
  -- From the sites. Not set if only games have it.
  receive_time TEXT,
  -- The paths of the games that have it, as a JSON list, by their position.
  games TEXT NOT NULL,
  -- The paths of the sites that have it, as a JSON list, by their priority.
  sites TEXT NOT NULL,
  -- The title that a site says, for a song that the library does not have.
  display_name TEXT,
  score_percent REAL,
  ex_score_percent REAL,
  hard_ex_score_percent REAL,
  grade TEXT,
  -- Not set if the site does not say.
  passed INTEGER,
  fail_offset_seconds REAL,
  music_rate REAL,
  judgments TEXT,
  CHECK (play_time IS NOT NULL OR receive_time IS NOT NULL)
) STRICT;

CREATE INDEX play_player ON play (player, hash);

CREATE INDEX play_hash ON play (hash);

-- An event, joined from the spreadsheet and our corrections (ADR-0038). It is made again from the saved answers.
CREATE TABLE event (
  path TEXT NOT NULL PRIMARY KEY,
  -- The JSON of `Event`, without its state. That is worked out at each read.
  value TEXT NOT NULL,
  -- `display_name` without capitals and accents, for `search()`.
  search TEXT NOT NULL,
  -- The slug of its name.
  slug TEXT NOT NULL,
  -- Still going on, whatever the dates say. From our short list of corrections.
  ongoing INTEGER NOT NULL DEFAULT 0
) STRICT, WITHOUT ROWID;

CREATE INDEX event_slug ON event (slug);

-- A step artist, joined from the sites and the spreadsheet (ADR-0039). It is made again from the saved answers.
CREATE TABLE step_artist (
  path TEXT NOT NULL PRIMARY KEY,
  -- The JSON of `StepArtist`.
  value TEXT NOT NULL,
  -- Its names, without capitals and accents, for `search()`.
  search TEXT NOT NULL
) STRICT, WITHOUT ROWID;

-- The names of each step artist, by their slugs, to link credits.
CREATE TABLE step_artist_name (
  slug TEXT NOT NULL PRIMARY KEY,
  step_artist TEXT NOT NULL REFERENCES step_artist (path) ON DELETE CASCADE
) STRICT, WITHOUT ROWID;

-- What a text of the library names, if every part is a known step artist.
CREATE TABLE credit_step_artist (
  text TEXT NOT NULL,
  step_artist TEXT NOT NULL REFERENCES step_artist (path) ON DELETE CASCADE,
  PRIMARY KEY (text, step_artist)
) STRICT, WITHOUT ROWID;

CREATE INDEX credit_step_artist_artist ON credit_step_artist (step_artist);

-- What the catalogue has from each site. Empty if Grooverr reads no site in the background.
CREATE TABLE catalogue_site (
  site TEXT NOT NULL PRIMARY KEY,
  -- When its lists in the catalogue were read: the oldest of them. Not set if one is missing, or if the site is off.
  read_time TEXT
) STRICT, WITHOUT ROWID;

-- A pack as its makers published it, joined from the sites that are on (ADR-0037). It is made again from the saved answers.
CREATE TABLE publication (
  path TEXT NOT NULL PRIMARY KEY,
  -- The JSON of `Publication`, without `pack`, which is made at each read.
  value TEXT NOT NULL,
  -- `display_name` without capitals and accents, for `search()`.
  search TEXT NOT NULL,
  -- The slug of `display_name`, for the link to a pack and to an event.
  slug TEXT NOT NULL,
  -- A JSON list of the paths of the sites that offer it or have numbers of it.
  sites TEXT NOT NULL,
  -- A JSON list of what sites know the pack: pairs of the path of the site and the ID there.
  site_packs TEXT NOT NULL
) STRICT, WITHOUT ROWID;

CREATE INDEX publication_slug ON publication (slug);

-- The chart hashes of each publication, from the packs of ArrowCloud (ADR-0037). It is made again with the publications.
CREATE TABLE chart_publication (
  hash TEXT NOT NULL,
  publication TEXT NOT NULL REFERENCES publication (path) ON DELETE CASCADE,
  PRIMARY KEY (hash, publication)
) STRICT, WITHOUT ROWID;

CREATE INDEX chart_publication_publication ON chart_publication (publication);

-- The songs of the catalogue that have each chart, by the same join as ListPublicationSongs (ADR-0037).
CREATE TABLE chart_publication_song (
  hash TEXT NOT NULL,
  -- Of a `PublicationSong`.
  path TEXT NOT NULL,
  -- If its pack is the most played one of those with this chart.
  most_played INTEGER NOT NULL,
  PRIMARY KEY (hash, path)
) STRICT, WITHOUT ROWID;

CREATE INDEX chart_publication_song_path ON chart_publication_song (path);
