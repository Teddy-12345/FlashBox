-- 游戏档案、用户状态和存档共用事务；两种编号始终分开。
PRAGMA foreign_keys = ON;
CREATE TABLE IF NOT EXISTS games (
  id TEXT PRIMARY KEY,
  namespace TEXT NOT NULL CHECK(namespace IN ('offical', 'user')),
  title TEXT NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  genre TEXT NOT NULL DEFAULT '',
  controls_json TEXT NOT NULL DEFAULT '[]',
  variant_json TEXT NOT NULL,
  logo TEXT,
  screenshots_json TEXT NOT NULL DEFAULT '[]',
  content_sha256 TEXT NOT NULL,
  size_bytes INTEGER NOT NULL CHECK(size_bytes > 0),
  installed INTEGER NOT NULL DEFAULT 1 CHECK(installed IN (0, 1)),
  last_played_at INTEGER,
  play_token TEXT,
  UNIQUE(namespace, content_sha256),
  CHECK(substr(id, 1, length(namespace) + 1) = namespace || '-')
);
CREATE TABLE IF NOT EXISTS game_saves (
  game_id TEXT NOT NULL REFERENCES games(id),
  save_key TEXT NOT NULL,
  data TEXT NOT NULL,
  PRIMARY KEY(game_id, save_key)
);
