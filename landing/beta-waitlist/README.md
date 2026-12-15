# Private beta waitlist

The canonical homepage reveals the form only after the same-origin Pages
Function confirms both tables exist in its production binding. Noncanonical
preview URLs show a local-only form whose submit is intercepted; no request is
sent. Missing production configuration keeps the form hidden and the demo and
self-hosting alternatives visible. The function has
no public list/export endpoint and does not create accounts, workspaces or send
emails.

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

## Managed beta feedback retention

Managed beta feedback is stored in the application's PostgreSQL database,
separate from the waitlist D1 database. During each beta review, an authorized
database operator must manually remove feedback once it is handled and remove
outstanding feedback older than 90 days. The application does not schedule this
deletion or provide an individual feedback-delete action.

Feedback notes, replies, status events and webhook deliveries reference the
feedback record and are deleted with it by the database's cascade rules. Before
deleting a canonical feedback record, review and resolve its duplicate
references; the canonical link does not cascade automatically.

## Embed the beta form

Embed the form on an approved site without installing the feedback widget.
The iframe submits only to the same Pages Function as the landing; the parent
receives no submitted email or completion data. Preview submissions are never
sent. This does not open registration or send an invitation.

```html
<iframe
  src="https://feedback.profiletailors.com/beta/embed/"
  title="Request Margindrop beta access"
  sandbox="allow-forms allow-scripts allow-same-origin allow-popups allow-popups-to-escape-sandbox"
  referrerpolicy="no-referrer"
  loading="lazy"
  height="440"
  style="display: block; width: 100%; border: 0"
></iframe>
```

The current HTTPS parent-origin allowlist is configured in
`landing/public/_headers` under `/beta/embed*`. To authorise another website,
add its exact HTTPS origin to `frame-ancestors`, deploy through Pages, and check
that the embed response includes the policy before publishing the snippet.
If the parent sets `frame-src`, it must also permit
`https://feedback.profiletailors.com`. Leave `allow-same-origin` enabled so the
iframe can call the Pages Function on its own origin.
