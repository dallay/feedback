# Margindrop SaaS tenancy — design draft

See [workspace membership, closure and retention](workspace-lifecycle.md) for active ownership and deletion rules.

Status: workspace tenancy and invitation-only onboarding (including automatic personal workspace provisioning; see [personal workspace onboarding](personal-workspace.md)) are active in production (`deploy/production/docker-compose.yml` sets `WORKSPACE_INVITATIONS_ENABLED: 'true'` on `web` and `worker`). Public signup remains closed, and database-level controls such as PostgreSQL RLS with restricted production runtime roles remain pending.

## Decision

Use Workspace as the tenant/account boundary. A User is a global identity; a
Membership gives the user a role in one Workspace. Existing Project remains
the widget-installation unit, not an additional tenant. Use a single database
and explicit URL context under /w/{workspace}; session remembers a last
selection for convenience, never for authorization. Do not infer access from
a client-supplied workspace ID or expose one customer's existence to another.

Keep Laravel Rust, Vue/Inertia and PostgreSQL. Start with a small first-party
layer. laravel-organization remains a reference: its tenant lookup/scope ideas
fit, but it would add another project model unless configured otherwise and
its optional RLS default outside a resolved tenant is not suitable for this
deployment. Do not enable its provider, install it, or add policy exceptions.

## Product

- Workspace switcher and workspace-scoped inbox, projects and project settings.
- Owner manages membership and invitations; members triage feedback. Begin with
  two roles; add more only once there is a concrete need.
- Before a verified invitation is accepted, check its recipient identity and
  expiry; store only a token hash and consume it atomically, once. Public
  registration is a separate rollout decision, not a prerequisite for tenancy.
- Billing, quotas, custom domains, tenant deletion and shared suite SSO are
  out of the first release.

## Technical boundary

- Enforce membership on every team route and read/write within that workspace.
  Resolve old logged-in URLs by the authorized workspace, never by global access.
- Preserve IDs, origins and public widget URLs. The anonymous widget resolves
  only the minimal public project mapping, checks the existing exact Origin,
  and enters a transaction for that workspace. Public ID is not a credential;
  it must never be able to read private inbox contents.
- Enforce data consistency with tenant-aware foreign keys on projects, feedback
  and descendants. Run PostgreSQL RLS fail closed, using transaction-local
  context and a runtime role without table ownership, superuser or BYPASSRLS.
  Migration operations use an independently configured role. No remote mail
  calls while holding a database transaction; use short scoped DB operations.
- Queue envelope binds the workspace to the reply. Persisted pre-change jobs
  need a bounded compatibility path or a verified drain before enforcement.
- DB/cache/queue resources that are framework-global do not confer tenant
  access. Any tenant-derived keys must include the workspace ID.

## Rollout

1. Add workspace and membership data; backfill the existing single-owner data
   into one legacy workspace in a staging copy. Abort on ambiguous ownership;
   never assign historical data to a newly registered account. Test fresh and
   populated databases. Keep original IDs and foreign-key relationships.
2. Switch routes, widget boundary and worker to explicit context; audit every
   data access path. Introduce selector and team onboarding separately from
   public signup, preserving current login and landing.
3. Enforce database policies only after all application processes use scoped
   access and the dedicated role works on staging. Test rollback compatibility
   with the actual prior image, or specify rollback before enabling enforcement.
   Roll out through the existing release, OCI digest, promotion PR and Dokploy.

## Evidence

A disposable PostgreSQL 18.6 smoke used synthetic workspaces A/B and a
non-privileged SQL role. It verified no context sees zero rows, A and B see
their own rows, writes for another tenant are denied, cross-tenant FK links
are rejected, and COMMIT clears the context on the same connection. No real
application handlers, public widget, background jobs or production were tested.
Application acceptance requires PostgreSQL integration tests across those
paths plus a two-tab workspace-switch E2E and upgrade rehearsal.

## Implementation sequence

1. **Foundation:** Add portable workspaces and workspace memberships migrations.
   Test unique slugs, one membership per workspace/user, valid roles and
   independent roles in two workspaces. Keep production path and account
   provisioning unchanged until authorization is enforced everywhere.
2. **Private and public boundaries:** Add scoped project ownership and migrate
   legacy data; centralize membership and project resolution; scope dashboard,
   projects, origins, notes, status, issue links and replies; scope anonymous
   widget writes and queue jobs independently. Test HTTP and jobs for two
   disjoint tenants and one user belonging to both. Preserve embedded URLs.
3. **Database enforcement:** Separate database roles, validate staged
   migrations on PostgreSQL, enforce RLS and tenant-aware foreign keys, test
   missing context and connection reuse with the runtime role.
4. **Invitation-only onboarding:** Add workspace switcher and membership UI,
   expiring single-use invitations and acceptance with verified identity.
   Test replay, wrong recipient and role limits; no open registration.
   Rehearse versioned rollout before the production promotion.

## Phase 2a: private routes and legacy upgrade

Existing private URLs resolve the signed-in user's **only** membership. Zero
or multiple memberships return 404 on those URLs; there is no query/header
override. Projects and feedback are constrained before pagination or lookup.
Owners can create projects and manage origins or appearance; members can triage
within their workspace. No invitation endpoints or workspace selection are
enabled in this phase.

The migration attaches existing projects to a reserved legacy workspace and
grants membership only to an unambiguous single existing user. A nonempty
project table without an owner, or multiple existing users, aborts the
migration. A fresh install still requires the existing owner command to
provision the first account. Existing project IDs, origins, widget paths and
feedback rows stay unchanged. A project with no assignment is never returned
by private routes.

**Production gate:** rehearse on a copy or representative staging data,
confirm the legacy owner and backup, quiesce the old web processes before
applying the migration so older processes cannot create unassigned projects
during a rolling deployment, and verify an authenticated inbox and public
widget after restarting. Until explicit tenant context also covers public
widget writes and the reply worker, and PostgreSQL enforcement has been
verified with the non-owner runtime role, do not onboard another workspace.
Do not roll back to an old image that ignores tenant boundaries after a second
workspace is onboarded.

## Phase 2b: choose a workspace per tab

The authenticated workspace picker lists only memberships. Explicit routes
under `/w/{workspace}` authorize that membership on every private operation.
Links and Inertia form actions stay in the selected path. Choosing a workspace
in one tab does not write the session or change the selection in another.
Older routes still work for users with one membership; an ambiguous legacy
dashboard opens the picker, and ambiguous direct project access is denied.
There are still no invitation routes. Anonymous widget and worker tenant
context, production database enforcement, and actual onboarding remain
independent rollout gates.

## Phase 2c: scope anonymous writes and queued replies

```mermaid
flowchart LR
    W[Widget project ID and exact Origin] --> A[Assigned project and saved origin]
    A --> T[Recheck the binding inside the write transaction]
    T --> F[Insert feedback or record presence for that project]
    U[Authorized private reply] --> J[Reply ID plus workspace ID]
    J --> C[Claim reply through feedback and project ownership]
    C --> M[Recheck recipient and consent before provider I/O]
    M --> S[Record delivery only on the same scoped claim]
```

The public loader and embed URLs remain stable. Unassigned projects do not
accept new writes, and the embed returns 404. The widget never takes workspace
identity from the visitor payload. The worker does not claim or send replies
whose ownership chain disagrees with the job. Pre-change jobs that lack a
workspace ID are restricted to the reserved legacy workspace; drain or
inspect the backlog before onboarding workspaces. When promoting, replace
old workers before onboarding another workspace: old binaries still lack
the new scope check. This phase adds no database migration or RLS, no change
to registration, and no new invitation endpoints.

## Phase 3a: PostgreSQL enforcement rehearsal

Run `bash scripts/test-postgres-workspace-isolation.sh` from the repository
root with Docker and the Rust toolchain available. The runner creates a new
localhost-only PostgreSQL cluster, runs the current application migrations,
seeds two synthetic workspaces, runs its assertions on one connection, and
removes the container. It never uses the caller's database URL. CI runs the same
rehearsal on PostgreSQL 17. To test another locally available PostgreSQL image,
set `FEEDBACK_REHEARSAL_POSTGRES_IMAGE` explicitly.

The baseline confirms a non-owner database role can see both workspaces under
the current schema. The rehearsal backfills workspace IDs, adds non-null and
composite reference constraints, then makes each of the six tenant data tables
fail closed for that role. The checks cover A/B visibility, an allowed insert,
denied cross-tenant insert/update/delete, denied foreign-key mismatches, and
context cleanup on the same connection after both commit and rollback.
Missing or invalid context exposes no rows.

**Not a production migration.** This only exercises SQL against the migrated app
schema. The app does not set transaction-local workspace context or write the
new descendant columns yet, so running this SQL against a live deployment
would break it. The rehearsal role is not the final app role. Application
integration needs to derive context from verified membership, the approved
widget-origin mapping or the scoped queue envelope, on the same connection
as the data access. PostgreSQL custom settings are not authentication and do
not protect against a client that can execute arbitrary SQL as the app role.
Pre-context widget and worker lookups need a tightly constrained locator;
do not give the app role unscoped reads of tenant tables. Prove legacy
bootstrap, migration/backup and app paths with the restricted runtime role
before deciding how and when to activate policies. No onboarding yet.

## Phase 3b: expand stored ownership without enforcing policies

The application migration adds nullable workspace ownership to widget
origins, feedback, notes, status history and replies. It inherits ownership
from the project and then from the feedback row in one migration. Existing
IDs, referential links, queued reply states and public widget URLs stay
unchanged. Unassigned data remains unassigned; do not guess an owner.

Current writers now copy the authorized workspace from the selected project
or from the widget's transaction-checked mapping, never from input. An old
process can still write an unlabeled descendant during an upgrade, so this is a
schema expansion, not full database isolation. Keep existing application
scopes. After upgrading all writers, rehearse a final backfill, require zero
unassigned rows (or explicit reconciliation), add composite constraints,
and test transaction-local context across authorized HTTP routes and workers
with the restricted runtime role before activating RLS. Reusing the existing
widget/worker locator has to be tested under that role. Do not onboard another
workspace or enable invitation links on the basis of this expansion.

The SQL rehearsal now starts with the application-owned columns and separately
exercises the stricter backfill, constraints and policies. Neither this PR nor
the rehearsal schedules a production migration or changes the owner tour.

## Phase 3c: transaction-local workspace for widget writes

Feedback submission and presence updates now use the workspace from the
server-verified origin mapping. The PostgreSQL adapter sets
`app.workspace_id` on the same connection as the origin recheck and write.
Successful nested scopes restore the previous context, failed scopes roll
back, and a nested scope cannot change the active workspace. SQLite uses
the same transaction without a PostgreSQL setting.

```mermaid
flowchart LR
    O[Resolve exact saved widget origin] --> T[Begin transaction]
    T --> W[Bind verified workspace to PostgreSQL transaction]
    W --> L[Lock and recheck saved origin]
    L --> D[Insert feedback or record presence]
    D --> R[Restore context and commit]
```

This does not activate row-level security or grant privileges. Public embed
and origin lookup, private routes and the reply worker still need restricted
bootstrap or transaction wiring before enabling database policies. After a
full writer rollout, reconcile legacy rows and rehearse composite constraints
separately. No changes to invitations, queue payloads or the owner tour.

## Phase 3d: transaction-local workspace for reply delivery

The worker binds the workspace from the server-queued job before reading or
claiming a reply, and from the persisted lease before finalizing it. The
ownership-chain check remains in both transactions. Legacy job envelopes
continue to resolve only to the reserved legacy workspace. Each database
claim retry opens a new transaction and binds the workspace again. The
provider is called only after the claim commits and before finalization;
database retries never retry sending email.

The PostgreSQL test injects a serialization failure during the first claim,
then checks the binding in both claim and finalization and that the fake
provider was called once without a workspace context. This phase does not
change job envelopes or activate policies. Private routes and public bootstrap
queries still need their own restricted-role rehearsal.

## Phase 3e: transaction-local workspace for private inbox reads

The inbox page and feedback details first resolve membership for the signed-in
user and selected workspace. Their database reads run inside that workspace's
PostgreSQL transaction, including pagination totals and the detail timeline.
The existing project and feedback filters remain in place. Rendering happens
after the transaction, and no workspace is accepted from a request body.

The PostgreSQL integration test uses test-only views that hide feedback and
notes without a matching context. It checks ordered requests for two workspaces,
the inbox total, notes, continued 404s for cross-workspace IDs and context
cleanup between requests. No views, roles or policies are deployed. Private
writes, remaining project reads and bootstrap lookups are separate work.

## Phase 3f: transaction-local workspace for private feedback writes

Private notes, status changes, issue links and queued replies resolve the
signed-in user's membership before opening a scoped transaction. Project
and feedback lookups then run inside that transaction. Status changes keep
their row lock and database retry policy; the state and history update commit
together. Replies still check consent and the request key. Queue dispatch
happens after the write commits, so a synchronous worker is not called
inside the HTTP transaction.

The PostgreSQL integration test uses test-only triggers to verify the
context on the actual writes, including the status history and queued reply.
The queue and mail are faked. No production policies, invitations,
project-management routes or public APIs are changed here.

## Phase 3g: transaction-local workspace for projects and allowed origins

Private project list and detail queries use the transaction bound to the
signed-in user's verified membership. Project creation with its initial
origin, appearance changes, and adding or removing an origin use the same
boundary and preserve the owner-only checks. Deleting an origin now looks it
up by both origin ID and authorized project ID.

The PostgreSQL integration test uses write guards and read-only rehearsal
views to verify the real HTTP paths and context cleanup. No policies or
rehearsal views are deployed. The public widget bootstrap and the restricted
runtime-role rehearsal remain separate work.

## Phase 3h: private HTTP rehearsal with PostgreSQL RLS

The PostgreSQL run of `projects_and_paginated_inbox_only_show_the_members_workspace`
now uses real row-level policies on the six tenant tables. The test creates a
non-login, non-owner role with no bypass privileges and switches to it on
Laravel's rollback-only test connection. SQLite still runs the same HTTP
scenarios without RLS. This replaces test views that hid unscoped rows but did
not exercise a restricted role.

The test checks that unscoped queries see no tenant rows, each workspace can
browse its own projects, inbox, grouped detail and notes, private note writes
persist with the authorized workspace, and attempts across workspaces receive
the `404` status. It also checks the effective role and verifies the absence of
residual workspace context on the same connection. The SQL rehearsal continues
to cover composite keys, malformed context and direct database denial separately.

This is not a production role or policy migration. Widget bootstrap, a full
worker and widget run with restricted roles, legacy-data reconciliation, and
an isolated staging rehearsal remain prerequisites to production enforcement.

## Phase 3i: public widget rehearsal with a restricted PostgreSQL role

The embed and exact-origin lookup bind the requested public project ID
only for the metadata read, then clear it before handling any writes.
The resulting saved origin mapping, not the public ID or request body,
determines the workspace for submission and presence updates. Both writes
still recheck the project/origin pair inside their workspace transaction.
The embedded URLs, CSP and CORS contract are unchanged.

`public_widget_routes_work_under_restricted_postgres_role` exercises the
real HTTP routes against PostgreSQL row-level policies for two synthetic
workspaces. It tests embed, preflight, submission, presence, origin
mismatches and empty unscoped reads on the reused connection. The project
ID is a public locator, not a credential. The test-only role and policies
are not production grants; production still needs least-privilege roles,
tenant-aware constraints and a staging rehearsal (including database-backed
cache/session/queue paths). The worker has not been proven under its
restricted role by this test. No production policies or invitations are
enabled.

## Phase 4a: inactive invitation core

The invitation use cases and persistence adapter are available for testing,
but nothing calls them from HTTP, the CLI, or a worker. There is no signup,
email, link-sharing endpoint, or production switch in this phase.

A workspace owner can issue a member invitation in the application use case.
The adapter rechecks the owner membership and stores only a SHA-256 digest
of the 256-bit bearer token, expires it after 24 hours, and does not store a
user-selected role. Redemption currently supports existing authenticated,
verified users only. The adapter checks the invited address, consumes the
invitation and inserts membership in one transaction. Duplicate redemption
cannot grant a second membership or lower an existing role.

Before exposing any route, add default-off configuration, owner-facing
management including revocation, guarded link handling, and onboarding for
new recipients that proves mailbox ownership without enabling sign-up.
Exercise issuance, redemption and rollback with the intended staging roles
and persistent queue before a production pilot.

## Phase 4b: inactive mailbox enrollment and revocation

There are still no invitation routes or transports. A workspace owner can
revoke an unused invitation by ID; the transaction rechecks ownership of
that workspace. Revocation and consumption are mutually exclusive on the
same row. Earlier invitations are existing-account-only: they cannot create
or verify an account.

New-account enrollment accepts only an explicit mailbox-only invitation.
The future delivery adapter must send its bearer token solely to the saved
invitee address and never return it to the issuing owner, logs or UI.
The transaction uses that stored address, never an address from the form.
It creates a verified account with a Laravel-hashed password, consumes the
invitation, and inserts one member role in the same transaction. An existing
account must authenticate separately; enrollment cannot replace its password
or change verification. Any failed membership write leaves no account or
consumed invitation. Synthetic tests exercise both acceptance paths and
revocation without real mail.

Next: add a server-side delivery adapter and route/UI entry points behind an
explicit flag off by default. Keep the token out of request URLs and logs,
throttle the POST, and exercise the complete flow in an isolated staging
environment before deciding whether to enable the pilot.

## Phase 4c: guarded browser and delivery flow

All invitation routes return not found while `WORKSPACE_INVITATIONS_ENABLED`
is false (the default). Owner management is scoped to the explicit workspace:
create an invitation, view up to 50 recent invitations and revoke an unused
one. The membership check is repeated for mutations. The owner never
receives the token from the app. A successful response means the named mail
provider accepted the message, not that it reached the inbox.

The server builds the link from the configured HTTPS `APP_URL`, never the
request's host. Resend is selected by name, never the default log/failover
mailer. The server stores only the digest. Provider errors and timeouts are
not retried automatically: an unconsumed token is revoked and the owner
can issue another if needed. The public GET is read-only. The recipient
screen reads the fragment into memory and removes it from the address bar,
then sends it in a CSRF-protected same-origin POST. Invitation pages use
`Cache-Control: no-store` and `Referrer-Policy: no-referrer`. Existing
users sign in and reopen the same email; email-only links may instead
create a new member as described above. There is still no public signup
without an invitation.

Historical Phase 4c note: the production flag was initially kept off during
this phase, and its original synchronous delivery is superseded by the
worker-only design below. Staging uses a restricted sender and disables click
tracking so the bearer URL is not rewritten. HTTP tests fake mail and verify
the link and recipient. Playwright uses a debug-only test seed so it checks
the real screens and the real enrollment transaction without touching a
provider. CI attaches default-off, owner and mobile recipient screenshots to
the invitation evidence artifact.

## Phase 4d: send from the queue worker

The web process persists an invitation request and dispatches a database
job containing only the invitation ID. It does not create a bearer link
or call a provider. The default and named invitation connections must both use the database
queue; an inline or discard queue is rejected. Keep the web
service without the Resend credential or outbound mail network.

The worker makes a single, scoped claim before minting the token; the
digest is stored and the raw token lives only in the sending process.
Provider I/O runs after the claim commits. Repeated jobs do not resend.
If the provider result is ambiguous or a worker dies mid-send, the next
attempt records delivery as unconfirmed and invalidates the unused link.
A late provider result cannot undo a revocation or redemption. If the
request was persisted but queue dispatch was interrupted, submitting the
same email again while it is queued dispatches the same invitation ID.
An explicit new invite after an unconfirmed outcome creates a new link;
there is no automatic resend.

### Current production status

The application default for `WORKSPACE_INVITATIONS_ENABLED` remains `false`,
while production Compose (`deploy/production/docker-compose.yml`) enables
`WORKSPACE_INVITATIONS_ENABLED: 'true'` on both `web` and `worker`.
New-account invitation enrollment atomically provisions one private personal
workspace alongside the invited team membership (see
[personal workspace onboarding](personal-workspace.md)); public signup
remains closed, and PostgreSQL RLS enforcement with restricted production
runtime roles remains pending.

During any future release rollout or re-enablement, keep `web` and `worker`
on the same release and flag value. To suspend invitations in production,
set `WORKSPACE_INVITATIONS_ENABLED: 'false'` on both processes, update this
status and [the production runbook](../deploy/production/README.md), and
restart/drain the worker; an already in-flight provider call cannot be
cancelled by changing configuration.

## Private beta workspace creation

The creation routes are off by default. To enable them, the deployment operator
must configure `WORKSPACE_CREATOR_USER_ID` as the immutable database ID of the
one existing account authorized to run the pilot. Confirm that account in the
live environment rather than copying an ID from another database. Do not equate
being an owner of a workspace with permission to provision a new one.

The router checks the authenticated account before parsing the form. The
storage adapter creates the empty workspace and its first owner membership in
one transaction. It does not create user accounts, send email, enable
invitations, or change membership in an existing workspace. Clear the setting or
set it to `0` to stop further creation without deleting existing spaces.
