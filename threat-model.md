# Feedback / Margindrop Threat Model

## 1. Repository at a Glance

This repository contains two deployable web surfaces. The main application uses Rust with `laravel-rust`, Vue 3, Inertia, and PostgreSQL. It provides an authenticated owner dashboard, workspace/project management, a public feedback widget, and queue workers for email and webhooks. The separate Astro site in `landing/` provides public product pages and a beta waitlist API. Docker, deployment manifests, CI workflows, and dependency lockfiles are security-relevant parts of the release path.

The main application serves the widget loader and iframe as well as private dashboard pages. The project ID in the widget URL is public; it is not an authentication credential. Workspace membership, not a workspace slug or project ID supplied by the browser, is the authorization boundary. See [the web routes](src/routes/web.rs), [the API routes](src/routes/api.rs), [the tenancy design](docs/workspace-tenancy.md), and [the webhook design](docs/webhooks.md).

Out-of-scope surfaces include test-only fixtures, generated or vendored code, local demos, and documentation examples unless a production workflow consumes them. The landing site, deployment files, and CI workflows are in scope because they are deployable or privileged surfaces.

## 2. Assets and Privileges

- Owner and member identities, password credentials, authenticated sessions, and CSRF state.
- Workspace membership and roles; private project settings, authorized origins, feedback status, notes, issue links, and reply state.
- Visitor-submitted feedback text, optional email and reply consent, and reproduction context such as page paths and application versions.
- Workspace invitation addresses, token digests, expiry and acceptance state; raw invitation tokens are bearer credentials during redemption.
- Per-project webhook endpoint configuration and signing secrets. The signing secret is shown once to the owner and must remain protected in storage and logs.
- Beta-waitlist email addresses, operator decisions, and the admin bearer token and provider credentials used by the landing functions.
- Database, session, queue, application-key, mail, and deployment credentials; build provenance and release artifacts.

Owners can create projects, manage origins and widget appearance, configure webhooks, and manage workspace invitations. Workspace members can access only resources in their authorized workspace. The queue worker can send approved visitor replies and configured webhook events. The beta-waitlist operator can view entries and coordinate invitations. Deployment and CI identities can publish or promote application artifacts and therefore have high privilege.

## 3. Trust Boundaries

- `public_http`: external visitors and browsers → the main application and public landing site.
- `widget`: an embedding website and anonymous visitor → the cross-origin widget iframe and feedback API. `FeedbackOrigin` checks exact registered origins for browser requests, but browser origin checks do not authenticate non-browser clients.
- `authentication`: unauthenticated request → an authenticated owner/member session. Login is private; the repository documents no public account signup.
- `workspace_tenant`: authenticated user and client-selected workspace slug → workspace data. The slug selects context but does not grant membership; each operation must resolve the user's membership.
- `browser_code`: application response and script sources → the user's browser security principal. Scripts must come from trusted, environment-appropriate sources; developer-only loopback tooling must not become production application code.
- `application_data`: web and worker processes → PostgreSQL, session/cache stores, and queue records. Tenant context and object ownership must be preserved across requests and jobs.
- `outbound_delivery`: queued application work → email providers and owner-configured webhook destinations. Webhook URLs and DNS answers cross the application server's network boundary.
- `landing_waitlist`: public landing-page browser → the beta-waitlist API and its storage; the admin API is a separate operator-only boundary guarded by a bearer token.
- `release`: source, dependencies, and CI credentials → built container images and production deployment. A change to a template or dependency can affect every user of the released application.

## 4. Attacker-Controlled Inputs

- **HTTP requests:** method, path, query, headers, cookies, and body reach web routes and API handlers. Route authentication, typed input validation, CSRF handling, exact-origin checks, and rate limits provide the closest controls; proxy behavior is deployment-dependent.
- **Widget submissions:** `message`, optional `email`, category, reply consent, Turnstile token, project ID, `Origin`, and reproduction context are supplied by anonymous clients. The handler validates fields, `FeedbackOrigin` resolves the project and exact origin, and submission limits apply. The project ID is public, and non-browser clients can forge headers.
- **Workspace and object identifiers:** workspace slugs, project IDs, feedback IDs, invitation IDs, and delivery IDs can be changed by clients. `PrivateWorkspace::for_request` resolves membership from the authenticated user; storage operations must also constrain objects to the resolved workspace and project.
- **Login and invitation data:** login email/password, invitation email, and redemption token/name/password are client-controlled. Login and invitation routes have throttles; invitation acceptance must enforce identity, expiry, one-time use, and token secrecy.
- **Project configuration:** project names, exact allowed origins, appearance fields, and webhook endpoint URLs are submitted by authenticated owners. Domain validation and workspace/owner checks are the closest controls. Webhook delivery also depends on safe DNS resolution, address validation, destination pinning, redirect policy, and bounded timeouts.
- **Beta waitlist:** the public endpoint accepts an email and request headers. The landing function checks the expected origin and content type, bounds the request body, validates the address, and applies a per-client rate limit. The landing admin API uses a bearer token; it does not check workspace ownership. The separate main-app invite handler checks the authenticated operator's workspace ownership before it queues an invitation.
- **Browser-loaded code:** the application and landing pages load scripts in user browsers. Any loopback or externally hosted script response must be treated as untrusted unless its source, environment, and policy are explicitly controlled. The application source does not define a CSP for owner pages; a deployment proxy may add one and must be verified.
- **Build and deployment inputs:** source changes, dependency versions, lockfiles, workflow configuration, image references, and CI secrets influence the shipped application. Review and release controls are required; do not treat test-only or local configuration as production policy.

## 5. Security Invariants

The code MUST preserve these rules:

- Authentication and authorization decisions come from server-verified identity and membership, never from client-supplied user or workspace identity.
- A request authenticated as one workspace member cannot read or mutate another workspace's data. Resolve ownership before lookup or mutation, and preserve the workspace scope in background jobs.
- A public project ID and an accepted browser `Origin` do not authorize access to private feedback, owner functions, or another tenant's data.
- User-controlled text, URLs, identifiers, and browser metadata cannot become executable code, unsafe redirects, arbitrary file writes, or server-side requests to private network resources.
- Owner application pages execute only trusted scripts. Development preview tooling is isolated from production pages, and the browser policy rejects unapproved script sources.
- Invitation tokens are short-lived, single-use bearer credentials; stored management data does not expose raw tokens. A webhook signing key is returned once after creation or rotation with `Cache-Control: no-store`; later responses, logs, and telemetry do not expose it.
- Webhook delivery uses the validated endpoint and public address for the duration of a request, does not follow redirects, and does not expose visitor message or contact data in event payloads.
- Anonymous inputs have bounded size and rate; optional bot verification does not replace authorization or tenant isolation.
- Release artifacts and CI credentials are protected from untrusted changes and are traceable to reviewed source.

## 6. Repository-Wide Failure Modes

- Authentication bypass, session confusion, CSRF, or privilege escalation in owner and invitation flows.
- Cross-workspace IDOR or data leakage through route parameters, queries, queue jobs, or unscoped persistence.
- Stored or reflected script execution from feedback, project configuration, landing content, or an untrusted script source.
- SSRF through webhook URL parsing, DNS changes, redirects, proxy settings, or address-classification gaps.
- Exposure or replay of passwords, sessions, invitation tokens, webhook secrets, waitlist admin tokens, or provider credentials.
- Anonymous feedback or waitlist abuse that causes excessive storage, queue work, provider costs, or service exhaustion.
- Incorrect consent or recipient checks that send visitor information to an unauthorized email address.
- Queue retries or concurrency that duplicate an invitation, reply, webhook, or tenant-scoped state change.
- Supply-chain compromise through dependency updates, CI workflow permissions, mutable image inputs, or release promotion.
- Production configuration that weakens CSP, cookie security, database role separation, egress controls, or secret handling.

## 7. Out-of-Scope Surfaces

- Tests, fixtures, and synthetic records are not production surfaces; they remain relevant when they encode security contracts or are run with privileged CI credentials.
- Generated, vendored, and build-output files are excluded unless the release process ships them or they affect the build result.
- Local demos and developer-only tools are excluded as standalone products. Any such tool included in a production template, bundle, or deployment is in scope.
- Documentation examples are not runtime controls. Deployment and security documents are evidence of intent, not proof that external infrastructure enforces the stated policy.

## 8. Assumptions and Open Questions

- The repository documents PostgreSQL as the runtime database and SQLite as a test option. Confirm production database roles, backups, network access, and any row-level security separately; the tenancy ADR describes some database controls as proposed or pending, not as verified production behavior.
- The repository does not fully define the production ingress/proxy policy. Confirm TLS termination, trusted proxy configuration, secure session-cookie attributes, rate-limit storage, request-size limits, and any CSP added outside the application.
- `FeedbackSecurityHeaders` sets `X-Content-Type-Options` and frame protections, while the widget handler sets its own `frame-ancestors` policy. Confirm that the production owner application receives a strict CSP and that no deployment exception allows untrusted or loopback scripts.
- The landing functions depend on provider bindings, secrets, and storage configuration that are not established by source alone. Confirm access policy, retention, backup, secret rotation, and deployment identity with the service owner.
- Confirm the actual production egress policy and verify that webhook DNS validation, address pinning, redirect handling, and proxy behavior match the repository's intended controls.
- Browser behavior for requests from production origins to loopback services varies by browser and deployment policy. Treat local preview script loading as a security boundary and verify that development tooling cannot execute in production sessions.
