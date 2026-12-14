CREATE TABLE IF NOT EXISTS beta_waitlist (
  email TEXT PRIMARY KEY NOT NULL,
  requested_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS beta_waitlist_rate (
  bucket INTEGER NOT NULL,
  client_key TEXT NOT NULL,
  attempts INTEGER NOT NULL,
  PRIMARY KEY (bucket, client_key)
);
