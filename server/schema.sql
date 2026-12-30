-- Base de données des comptes (Cloudflare D1).
CREATE TABLE IF NOT EXISTS users (
  id TEXT PRIMARY KEY,
  discord_id TEXT NOT NULL UNIQUE,
  name TEXT NOT NULL,
  avatar TEXT,
  created_at INTEGER NOT NULL,
  -- Augmente à chaque changement : un appareil demande seulement ce qui est nouveau pour lui.
  seq INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS sessions (
  -- Empreinte de la clé de connexion : la clé elle-même n'est jamais gardée.
  token_hash TEXT PRIMARY KEY,
  user_id TEXT NOT NULL,
  device_id TEXT NOT NULL,
  device TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  last_seen INTEGER NOT NULL,
  UNIQUE (user_id, device_id)
);
CREATE TABLE IF NOT EXISTS runs (
  user_id TEXT NOT NULL,
  id TEXT NOT NULL,
  seq INTEGER NOT NULL,
  device TEXT NOT NULL,
  -- Le fichier de la run, compressé (gzip) puis en base64.
  data TEXT NOT NULL,
  PRIMARY KEY (user_id, id)
);
CREATE INDEX IF NOT EXISTS runs_by_seq ON runs (user_id, seq);
CREATE TABLE IF NOT EXISTS notes (
  user_id TEXT NOT NULL,
  run_id TEXT NOT NULL,
  seq INTEGER NOT NULL,
  text TEXT NOT NULL,
  PRIMARY KEY (user_id, run_id)
);
CREATE INDEX IF NOT EXISTS notes_by_seq ON notes (user_id, seq);
-- Le code qu'une personne donne pour être ajoutée. À part de « users » : ce fichier peut être relancé tel quel.
CREATE TABLE IF NOT EXISTS friend_codes (
  user_id TEXT PRIMARY KEY,
  code TEXT NOT NULL UNIQUE
);
-- Une seule ligne par paire : `user_id` a demandé, `friend_id` accepte.
CREATE TABLE IF NOT EXISTS friends (
  user_id TEXT NOT NULL,
  friend_id TEXT NOT NULL,
  accepted INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL,
  PRIMARY KEY (user_id, friend_id)
);
CREATE INDEX IF NOT EXISTS friends_by_friend ON friends (friend_id);
-- Records écrits sur Discord ces derniers jours, pour ne pas annoncer deux fois la même chasse.
CREATE TABLE IF NOT EXISTS records (
  user_id TEXT NOT NULL,
  run_id TEXT NOT NULL,
  quest TEXT NOT NULL,
  players INTEGER NOT NULL,
  final_ms INTEGER NOT NULL,
  posted_at INTEGER NOT NULL,
  PRIMARY KEY (user_id, run_id)
);
