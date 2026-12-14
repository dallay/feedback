# Private beta waitlist

The static homepage reveals the form only after the same-origin Pages Function
confirms both tables exist in its production binding. Preview URLs and missing
configuration are disabled. The function has no public list/export endpoint
and does not create accounts, workspaces or send emails.

For a separate, approved rollout, create a dedicated Cloudflare D1 database,
apply `schema.sql`, bind it as `BETA_WAITLIST` on the production Pages project,
and set a random secret `BETA_WAITLIST_KEY`. Re-deploy the Pages project. Do not
reuse the production application database or its credentials. The existing
Pages deployment identity does not need permission to read the D1 records.
Reviewers with authorized D1 access can read requests and delete them.

Remove requests once handled and delete outstanding entries older than 90 days
during the beta review routine. The service stores normalized email and
submission time; the request limiter stores only time-windowed HMAC identifiers
and removes old buckets on the next accepted-format request. Never export
these identifiers. To disable the form, remove its binding or secret and
re-deploy; this does not delete existing requests.
