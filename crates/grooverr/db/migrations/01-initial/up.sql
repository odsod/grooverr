-- The lasting tables: what no file says (ADR-0021). Before the first release this file is edited freely, after it never
-- (ADR-0026).
--
-- A `path` is the full path of the API. Times are UTC in RFC 3339, enums are saved by name, and `problems` is a JSON list of
-- `Problem`. Songs and packs are named by their folders, never by a row of the index.

CREATE TABLE library (
  path TEXT NOT NULL PRIMARY KEY,
  folder TEXT NOT NULL UNIQUE,
  create_time TEXT NOT NULL
) STRICT;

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

CREATE TABLE indexer (
  path TEXT NOT NULL PRIMARY KEY,
  enabled INTEGER NOT NULL,
  cookie TEXT,
  state TEXT NOT NULL,
  problems TEXT NOT NULL DEFAULT '[]',
  retry_time TEXT,
  update_time TEXT
) STRICT;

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
  downloaded_bytes INTEGER,
  size_bytes INTEGER,
  -- For a single song: where it went.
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
  -- What the indexer says about the sync.
  sync TEXT,
  -- If the pack has all songs that were published. Not set if we do not know.
  complete INTEGER,
  create_time TEXT NOT NULL
) STRICT;

CREATE UNIQUE INDEX origin_folder ON origin (pack_folder, ifnull(song_folder, ''));

CREATE TABLE projection (
  path TEXT NOT NULL PRIMARY KEY,
  display_name TEXT,
  filter TEXT,
  -- Not set if the files stay as they are published.
  sync TEXT,
  state TEXT NOT NULL,
  -- Set by DeleteProjection. The row goes when the files are gone.
  must_delete INTEGER NOT NULL DEFAULT 0,
  problems TEXT NOT NULL DEFAULT '[]',
  pending_song_count INTEGER NOT NULL DEFAULT 0,
  create_time TEXT NOT NULL,
  update_time TEXT NOT NULL
) STRICT;

CREATE TABLE sync_choice (
  pack_folder TEXT NOT NULL,
  -- Not set for a choice for the whole pack.
  song_folder TEXT,
  sync TEXT NOT NULL,
  update_time TEXT NOT NULL
) STRICT;

CREATE UNIQUE INDEX sync_choice_folder ON sync_choice (pack_folder, ifnull(song_folder, ''));

CREATE TABLE pack_edit (
  pack_folder TEXT NOT NULL PRIMARY KEY,
  display_name TEXT,
  series_display_name TEXT,
  year INTEGER,
  update_time TEXT NOT NULL
) STRICT;

-- What we wrote to a file of a player and the game may write over. A lost edit is found by comparing the file with the index
-- (ADR-0005).
CREATE TABLE player_edit (
  player TEXT NOT NULL,
  -- `CHART`, `PACK` or `SERIES` for a heart, and `NAME` or `INITIALS`.
  type TEXT NOT NULL,
  -- The hash of the chart, or the name of the pack or series. Empty for a name.
  target TEXT NOT NULL,
  -- `SET`, `CLEAR`, or the new name.
  value TEXT NOT NULL,
  -- For a name or initials: what the game had. Only this is written over again, and not what the player chose in the game.
  old_value TEXT,
  update_time TEXT NOT NULL,
  PRIMARY KEY (player, type, target)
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
