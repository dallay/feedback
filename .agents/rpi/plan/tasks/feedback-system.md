# Feedback System — RPI Tasks

**Route:** Delegated direct **Status:** Ready **Updated:** 2026-12-10

## Goal

Create a Laravel for Rust application in this workspace for collecting feedback from external
websites through an embeddable widget. One owner manages multiple projects and their submissions.

## Approved decisions

- Backend: Laravel for Rust, which is currently in beta.
- Project defaults: app name `Feedback` and PostgreSQL database `feedback`.
- Frontend: Vue with Inertia and shadcn-vue; the official Rust starter defaults to React, so the
  scaffold needs adaptation.
- Data store: PostgreSQL.
- Widget: a copyable loader snippet opens an isolated iframe hosted by this application.
- Access: one authenticated owner; no customer sign-up or team accounts.
- Feedback: visitor message with optional email; owner can set status to new, in progress, or
  resolved.
- Security boundary: project-specific allowed website origins, a public project identifier only,
  browser-enforced origin validation, and rate limiting.
- Explicitly excluded from v1: public boards, votes, billing, attachments, and notifications.

## Tasks

- [x] Confirm a non-destructive scaffold path. Installed Laravel CLI 0.5.2 to `~/.laravel/bin` with
  `LARAVEL_CLI_NO_MODIFY_PATH=1`, which avoids shell-profile changes; CLI help confirms a named
  destination and `--rust` mode. Never use an overwrite option against the workspace root.
- [x] Reconcile the application tree with `tmp/plans/feedback-stage`. Preserve this task file, both
  approved plans, and the root `.gitignore`; replace the staged React entry/pages with Vue and
  exclude staged build output, `node_modules`, and runtime storage.
- [x] Configure Vue/Inertia and reuse the existing shadcn-vue components.
  `npx shadcn-vue@latest info --json` confirms Inertia, TypeScript, Tailwind v4, npm, and the `@/`
  aliases.
- [x] Implement owner login, guarded dashboard/project routes, project/origin management, and secure
  first-owner provisioning through `owner:provision`. There is no public signup or seeded default
  owner.
- [x] Implement the iframe loader relay, exact-origin CORS and framing policy, anonymous feedback
  validation/storage, per-project rate limits, status filtering/updates, and project-level
  isolation.
- [x] Add regression coverage for owner access, no signup/default user, projects/origins, CORS/CSP,
  submissions, validation, rate limits, project isolation, and status updates. A recorded RED→GREEN
  cycle covers qualified owner-email validation; pre-implementation RED output was not retained for
  every slice.
- [x] Run the backend suite against both SQLite and PostgreSQL, plus the frontend checks. All 32
  Rust tests passed on each database; PostgreSQL verification used five isolated test databases,
  each with six migration records and all four application tables. `npm audit --omit=dev` reports
  zero vulnerabilities; the full audit reports 24 findings in development tooling.

## Risks and constraints

- Laravel for Rust is beta and may include breaking changes before 1.0.
- Rust and Node.js meet the installation requirements. Laravel CLI 0.5.2 is installed user-locally.
  The backend suite passed with PostgreSQL and SQLite selected through database configuration. The
  current local PostgreSQL 17 service (`feedback-postgres-local`) has no persistent volume and uses
  loopback-only `trust` authentication; do not treat it as the deployment database. An unrelated
  PostgreSQL 18 service was left untouched. The production-only npm audit is clean; all 24
  full-audit findings are in development tooling.
- The workspace started empty and is not a Git repository. Preserve existing planning notes during
  scaffolding and do not initialize Git unless the project setup requires it and can be verified
  safely.

## Next

Implementation, backend and browser verification, and local PostgreSQL migrations are complete.
Before deployment, run migrations against the target PostgreSQL database and provision the owner
with `cargo run -- owner:provision`. The full audit still reports 18 moderate and 6 high
development-tool findings with no fix available in the current dependency tree.

## Observed scaffold map

- Rust configuration and session guard: `src/app.rs`; routes: `src/routes/`; handlers:
  `src/http/handlers/`.
- Models and migrations: `src/models/` and `database/migrations/`; test factory configuration:
  `src/testing.rs`.
- Inertia middleware and entry points: `src/http/middleware/handle_inertia_requests.rs`,
  `resources/views/app.html`, and `resources/js/app.ts` with Vue pages under `resources/js/pages/`.
- Frontend tooling: `package.json`, `vite.config.ts`, and `resources/css/app.css`; backend tests:
  `tests/api.rs`, `tests/auth.rs`, `tests/projects.rs`, `tests/origins.rs`, `tests/widget.rs`,
  `tests/feedback.rs`, `tests/feedback_management.rs`, and `tests/welcome.rs`; loader tests:
  `resources/js/widget/relay.test.ts`.
- The staged scaffold contained a session guard and `User` model, but no login or owner provisioning
  routes/pages. It initially defaulted to React; the workspace implementation replaces the React
  entry/pages with Vue/Inertia.
- The staged scaffold initialized no Git repository. Its generated `node_modules` and `target`
  directories are excluded from the root merge.

## Verification results

- Backend (PostgreSQL): `cargo test` with `DB_CONNECTION=postgres` and a disposable `DATABASE_URL` —
  32 passed, 0 failed. Five isolated test databases had six migrations and all four application
  tables.
- Backend (SQLite):
  `DB_CONNECTION=sqlite DATABASE_URL='sqlite://storage/app/test.sqlite?mode=rwc' cargo test --features laravel-rust/database-sqlite` —
  32 passed, 0 failed. The test harness honors database configuration instead of forcing SQLite.
- Frontend tests: `npm test` — 4 passed, 0 failed.
- Types: `npm run types:check` — passed.
- Production assets: `npm run build` — passed.
- Formatting: `cargo fmt --all -- --check` — passed.
- CLI: `cargo run -- list` includes `owner:provision`.
- PostgreSQL schema verification: migrations applied successfully, and a second run reported no
  pending migrations. The temporary PostgreSQL 17 environment was removed after verification; an
  unrelated PostgreSQL 18 service was left untouched.
- Local PostgreSQL migrations: the first invocation was cancelled because the application detected
  production mode; rerunning with `APP_ENV=local` applied all six migrations to `feedback`. A second
  run reported no pending migrations. The database contains six migration records and the expected
  application tables; the local PostgreSQL 17 container remains active and is not the deployment
  database.
- Browser embed smoke test: owner login, project creation, allowed-origin setup, snippet loading,
  iframe form rendering, submission from the approved origin (HTTP 201), and dashboard visibility
  passed. A submission from an unapproved origin was blocked by the browser and received HTTP 403;
  it was not stored. Temporary services and browser data were removed after the test.
- TDD evidence limitation: regression tests cover the requested behavior, but an explicit
  pre-implementation RED result was retained only for owner-email qualification, not for every
  behavior slice.
- Production dependency audit: `npm audit --omit=dev` — zero vulnerabilities. The full `npm audit`
  still reports 24 development-tool findings (18 moderate, 6 high), including transitive Stylus/Vite
  Plus and shadcn-vue CLI dependencies; no compatible fixes were reported.