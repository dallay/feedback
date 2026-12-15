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

CREATE TABLE IF NOT EXISTS beta_waitlist_decisions (
  email TEXT PRIMARY KEY NOT NULL REFERENCES beta_waitlist(email) ON DELETE CASCADE,
  state TEXT NOT NULL CHECK(state IN ('inviting', 'queued', 'discarded')),
  workspace TEXT,
  CHECK ((state = 'discarded' AND workspace IS NULL) OR
    (state IN ('inviting', 'queued') AND workspace IS NOT NULL))
);
