-- The lasting tables: what no file says (ADR-0021). Before the first release this file is edited freely, after it never
-- (ADR-0026).
--
-- A `path` is the full path of the API. Times are UTC in RFC 3339, enums are saved by name, and `problems` is a JSON list of
-- `Problem`. Songs and packs are named by their folders, never by a row of the index.

CREATE TABLE user (
  path TEXT NOT NULL PRIMARY KEY,
  display_name TEXT,
  -- Not set for a user who works only with keys.
  password_hash TEXT,
  role TEXT NOT NULL,
  -- The player can be gone for some time, so this is not a reference.
  player TEXT,
  create_time TEXT NOT NULL,
  update_time TEXT NOT NULL,
  -- When the role or the player last changed.
  access_update_time TEXT NOT NULL
) STRICT;

CREATE TABLE api_key (
  path TEXT NOT NULL PRIMARY KEY,
  user TEXT NOT NULL REFERENCES user (path) ON DELETE CASCADE,
  display_name TEXT NOT NULL,
  role TEXT NOT NULL,
  secret_hash TEXT NOT NULL UNIQUE,
  create_time TEXT NOT NULL,
  last_use_time TEXT
) STRICT;

CREATE INDEX api_key_user ON api_key (user);

CREATE TABLE session (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  user TEXT NOT NULL REFERENCES user (path) ON DELETE CASCADE,
  path TEXT NOT NULL GENERATED ALWAYS AS (user || '/sessions/' || id) STORED UNIQUE,
  -- The browser.
  display_name TEXT NOT NULL,
  token_hash TEXT NOT NULL UNIQUE,
  create_time TEXT NOT NULL,
  last_use_time TEXT NOT NULL,
  expire_time TEXT NOT NULL
) STRICT;

CREATE INDEX session_user ON session (user);

-- Where the packs are, as somebody said it (ADR-0056).
CREATE TABLE song_folder (
  path TEXT NOT NULL PRIMARY KEY,
  display_name TEXT NOT NULL UNIQUE,
  directory TEXT NOT NULL UNIQUE,
  -- 1 is the first. There are no gaps.
  position INTEGER NOT NULL,
  create_time TEXT NOT NULL,
  update_time TEXT NOT NULL
) STRICT, WITHOUT ROWID;

-- The games that somebody plays here (ADR-0056).
CREATE TABLE game (
  path TEXT NOT NULL PRIMARY KEY,
  display_name TEXT NOT NULL UNIQUE,
  type TEXT NOT NULL,
  directory TEXT NOT NULL UNIQUE,
  -- 1 is the first. There are no gaps.
  position INTEGER NOT NULL,
  -- A JSON list.
  game_courses_directories TEXT NOT NULL DEFAULT '[]',
  plays_enabled INTEGER NOT NULL DEFAULT 1,
  time_zone TEXT,
  create_time TEXT NOT NULL,
  update_time TEXT NOT NULL
) STRICT, WITHOUT ROWID;

-- Whose each profile of a game is. Each one that was ever seen has a row, so one that was taken away from a player stays apart.
CREATE TABLE profile_player (
  -- The profile and the player can be gone for some time, so these are not references.
  profile TEXT NOT NULL PRIMARY KEY,
  player TEXT NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TABLE site (
  path TEXT NOT NULL PRIMARY KEY,
  enabled INTEGER NOT NULL,
  state TEXT NOT NULL,
  problems TEXT NOT NULL DEFAULT '[]',
  retry_time TEXT,
  update_time TEXT,
  priority INTEGER NOT NULL DEFAULT 25,
  -- What was read before this is old.
  refresh_time TEXT
) STRICT;

-- What a source answered. All of it can be lost, because the source can be asked again.
CREATE TABLE site_answer (
  -- A site path, or another source of an answer. No reference, because not every source is a site.
  source TEXT NOT NULL,
  -- `newest`, `search:<words>`, `pack:<id>`, `release:<id>`, `all-packs`, `credit:<slug>` or `sheet`.
  query TEXT NOT NULL,
  -- A JSON answer, as the reader of the source made it.
  answer TEXT NOT NULL,
  read_time TEXT NOT NULL,
  PRIMARY KEY (source, query)
) STRICT, WITHOUT ROWID;

-- A player of a site that somebody chose: with `monitored`, or as a link of a player here (ADR-0046). Nobody else has a row.
CREATE TABLE site_profile (
  -- Such as `sites/arrowcloud/profiles/{id}`, with the ID of the site.
  path TEXT NOT NULL PRIMARY KEY,
  -- What the site says.
  display_name TEXT,
  page_url TEXT,
  region_code TEXT,
  play_count INTEGER,
  last_receive_time TEXT,
  monitored INTEGER NOT NULL DEFAULT 0,
  problems TEXT NOT NULL DEFAULT '[]',
  update_time TEXT,
  refresh_time TEXT,
  -- When the last reading started, and when one was last complete.
  start_time TEXT,
  read_time TEXT,
  full_read_time TEXT,
  -- The last play of the last complete reading. The next one goes back to it.
  read_until TEXT,
  -- Not set if no reading is going on.
  next_page INTEGER,
  -- If the reading goes back to the oldest play.
  full INTEGER NOT NULL DEFAULT 1,
  -- How many readings have started.
  reading INTEGER NOT NULL DEFAULT 0
) STRICT, WITHOUT ROWID;

-- Who a player here is on a site, at most one on each site.
CREATE TABLE player_link (
  -- The player can be gone for some time, so this is not a reference.
  player TEXT NOT NULL,
  site TEXT NOT NULL,
  site_profile TEXT NOT NULL REFERENCES site_profile (path) ON DELETE CASCADE,
  PRIMARY KEY (player, site)
) STRICT, WITHOUT ROWID;

CREATE INDEX player_link_site_profile ON player_link (site_profile);

-- What a site recorded of its players. A play without a result has no score and no judgments.
CREATE TABLE site_play (
  player TEXT NOT NULL REFERENCES site_profile (path) ON DELETE CASCADE,
  -- The ID of the site.
  id TEXT NOT NULL,
  -- The last reading that saw it.
  reading INTEGER NOT NULL,
  hash TEXT NOT NULL,
  receive_time TEXT NOT NULL,
  display_name TEXT,
  artist TEXT,
  steps_type TEXT,
  level INTEGER,
  score_percent REAL,
  ex_score_percent REAL,
  hard_ex_score_percent REAL,
  grade TEXT,
  passed INTEGER,
  music_rate REAL,
  -- The JSON of `Play.Judgments`.
  judgments TEXT,
  PRIMARY KEY (player, id)
) STRICT, WITHOUT ROWID;

CREATE INDEX site_play_receive_time ON site_play (player, receive_time);
CREATE INDEX site_play_hash ON site_play (hash, player);

-- What DeletePlay remembers, so that the copy on a site stays away (ADR-0048).
CREATE TABLE deleted_play (
  id INTEGER PRIMARY KEY,
  -- The path of the player.
  player TEXT NOT NULL,
  type TEXT NOT NULL,
  -- The hash of the chart or course.
  hash TEXT NOT NULL,
  -- The times that the play had.
  play_time TEXT,
  receive_time TEXT,
  music_rate REAL,
  judgments TEXT,
  delete_time TEXT NOT NULL
) STRICT;

CREATE INDEX deleted_play_chart ON deleted_play (player, hash);

CREATE TABLE download (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  path TEXT NOT NULL GENERATED ALWAYS AS ('downloads/' || id) STORED UNIQUE,
  display_name TEXT,
  type TEXT NOT NULL,
  state TEXT NOT NULL,
  problems TEXT NOT NULL DEFAULT '[]',
  release TEXT,
  url TEXT,
  file_name TEXT,
  -- The hidden file in `._grooverr/uploads` of an upload until it succeeds.
  source_file TEXT,
  user TEXT REFERENCES user (path) ON DELETE SET NULL,
  -- The song folder that it goes to. Not set if that is gone.
  destination TEXT REFERENCES song_folder (path) ON DELETE SET NULL,
  downloaded_bytes INTEGER,
  size_bytes INTEGER,
  -- For a single song: the names of its folders.
  pack_folder TEXT,
  song_folder TEXT,
  create_time TEXT NOT NULL,
  update_time TEXT NOT NULL
) STRICT;

CREATE INDEX download_user ON download (user);

CREATE TABLE download_pack (
  download INTEGER NOT NULL REFERENCES download (id) ON DELETE CASCADE,
  pack_folder TEXT NOT NULL,
  PRIMARY KEY (download, pack_folder)
) STRICT, WITHOUT ROWID;

-- Where a pack or a song came from.
CREATE TABLE origin (
  pack_folder TEXT NOT NULL,
  -- Not set for a whole pack.
  song_folder TEXT,
  page_url TEXT,
  -- Of a pack: the path of the release that its files are from.
  release TEXT,
  -- If the pack has all songs that were published. Not set if we do not know.
  complete INTEGER,
  create_time TEXT NOT NULL
) STRICT;

CREATE UNIQUE INDEX origin_folder ON origin (pack_folder, ifnull(song_folder, ''));

-- What we wrote to a file of a profile and the game may write over. A lost edit is found by comparing the file with the index
-- (ADR-0005).
CREATE TABLE profile_edit (
  profile TEXT NOT NULL,
  -- `CHART`, `PACK` or `SERIES` for a heart, and `NAME` or `INITIALS`.
  type TEXT NOT NULL,
  -- The hash of the chart, or the name of the pack or series. Empty for a name.
  target TEXT NOT NULL,
  -- `SET`, `CLEAR`, or the new name.
  value TEXT NOT NULL,
  -- For a name or initials: what the game had. Only this is written over again, and not what the player chose in the game.
  old_value TEXT,
  update_time TEXT NOT NULL,
  PRIMARY KEY (profile, type, target)
) STRICT, WITHOUT ROWID;

-- When a call made something that is only in files, because a file does not say it.
CREATE TABLE created (
  path TEXT NOT NULL PRIMARY KEY,
  create_time TEXT NOT NULL
) STRICT, WITHOUT ROWID;

CREATE TABLE activity (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  path TEXT NOT NULL GENERATED ALWAYS AS ('activities/' || id) STORED UNIQUE,
  method TEXT NOT NULL,
  -- Both can be deleted since, so they are not references.
  user TEXT NOT NULL,
  api_key TEXT,
  -- Only this user and Admins can see it. Not set if everybody can.
  owner TEXT,
  create_time TEXT NOT NULL
) STRICT;

CREATE INDEX activity_create_time ON activity (create_time);

CREATE TABLE activity_change (
  activity INTEGER NOT NULL REFERENCES activity (id) ON DELETE CASCADE,
  position INTEGER NOT NULL,
  type TEXT NOT NULL,
  resource TEXT NOT NULL,
  display_name TEXT NOT NULL,
  -- The names of the fields, as a JSON list.
  fields TEXT NOT NULL,
  PRIMARY KEY (activity, position)
) STRICT, WITHOUT ROWID;

CREATE INDEX activity_change_resource ON activity_change (resource);

-- A log of the work in the background, and never what there is to do (ADR-0050).
CREATE TABLE job (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  path TEXT NOT NULL GENERATED ALWAYS AS ('jobs/' || id) STORED UNIQUE,
  type TEXT NOT NULL,
  state TEXT NOT NULL,
  problems TEXT NOT NULL DEFAULT '[]',
  resource TEXT NOT NULL,
  requested INTEGER NOT NULL,
  done_count INTEGER NOT NULL,
  total_count INTEGER,
  new_song_count INTEGER,
  changed_song_count INTEGER,
  deleted_song_count INTEGER,
  create_time TEXT NOT NULL,
  end_time TEXT
) STRICT;

CREATE INDEX job_create_time ON job (create_time);
CREATE INDEX job_resource ON job (resource, type);

-- What somebody chose for the library. One row, or none until the first choice.
CREATE TABLE library_choice (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  sync_measurement_enabled INTEGER NOT NULL,
  videos_kept INTEGER NOT NULL DEFAULT 1,
  update_time TEXT NOT NULL
) STRICT;

-- The measured sync of songs (ADR-0051). All of it can be lost, but to measure a library again can take hours.
CREATE TABLE sync_measurement (
  -- The hash of the simfile and its music. So another name of a pack changes nothing.
  files TEXT NOT NULL PRIMARY KEY,
  -- The version of the method. A song with an older one is measured again.
  method INTEGER NOT NULL,
  -- Not set if there is a `failure`.
  bias_seconds REAL,
  confidence REAL,
  -- Why it cannot be measured: the end of a sentence about the file.
  failure TEXT
) STRICT, WITHOUT ROWID;
