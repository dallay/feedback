# AI Agent Instructions

> This file provides instructions for AI coding assistants working on this project.

<!-- agentsync:agent-config-layout:start -->

## Agent config layout

`.agents/` is the canonical source for shared instructions, skills, and commands in this project.

- Instructions: `.agents/AGENTS.md` is the canonical instructions file, and these `symlink` targets
  reflect it directly in `CLAUDE.md`, `.github/copilot-instructions.md`, `GEMINI.md`, `AGENTS.md`,
  `AGENTS.md`.

- Skills: `.agents/skills/` is the canonical skills directory.
    - `.claude/skills` reflects `.agents/skills/` directly because this target uses `symlink`.
    - `.codex/skills` reflects `.agents/skills/` directly because this target uses `symlink`.
    - `.gemini/skills` reflects `.agents/skills/` directly because this target uses `symlink`.
    - `.opencode/skills` reflects `.agents/skills/` directly because this target uses `symlink`.

- Commands: `.agents/commands/` is the canonical commands directory, `agentsync apply` populates
  command entries into `.claude/commands`, `.gemini/commands`, `.opencode/command`,
  `.zcode/commands`, and `agentsync status` validates those destinations as managed container
  directories rather than requiring the destination path itself to be a symlink.

<!-- agentsync:agent-config-layout:end -->

## Project Overview

Owner-operated feedback inbox: the owner creates projects, registers exact website origins, embeds
an iframe widget, and reviews anonymous submissions in a private dashboard. Backend
is [Laravel for Rust](https://github.com/laravel-rust) (crate `laravel-rust`, imported as `laravel`,
beta); frontend is Vue 3 + Inertia + Tailwind v4 + shadcn-vue.

Two surfaces:

- **Owner app** (`/login`, `/dashboard`, `/projects*`): session auth, `Authenticate` middleware
  group in `src/routes/web.rs`. No public signup and no default user.
- **Public widget** (`/feedback-loader.js`, `/embed/{project_id}`,
  `POST|OPTIONS /api/feedback/{project_id}`, `POST|OPTIONS /api/widget-presence/{project_id}`):
  anonymous, no auth.

## Commands

```sh
cp .env.example .env
cargo run -- key:generate
cargo run -- migrate                  # migrations are Rust files, not SQL
cargo run -- owner:provision          # interactive; refuses if a user already exists
corepack enable
pnpm install --frozen-lockfile
pnpm dev                              # server + queue worker + Vite together
```

- Root and `landing/` are independent pnpm projects with separate `pnpm-lock.yaml` files. Both pin
  `pnpm@12.26.0` in `packageManager`.
- `pnpm run dev:server` / `dev:queue` / `dev:vite` run individually (`queue:work` for the queue).
- `pnpm run demo` serves `demo/index.html` at `127.0.0.1:8080` (first free port ≥ 8080).
- Full verification order: backend tests → `pnpm test` → `pnpm run types:check` → `pnpm run build`.
- `pnpm run check` runs the vite-plus formatter, linter, and type-aware checks configured in
  `vite.config.ts` (`denyWarnings`); `pnpm run check:fix` applies fixes. Use `vp`-based scripts; do
  not reintroduce plain `vite`.
  Enforced by: node --test · `repo-structure.test.ts` (scripts use vp instead of vite).
- `pnpm run lint:e2e` runs type-aware `vp lint` with `--deny-warnings` across `e2e/` and
  `playwright.config.js`.

### Backend tests (SQLite, no Postgres needed)

```sh
DB_CONNECTION=sqlite DATABASE_URL='sqlite://storage/app/test.sqlite?mode=rwc' \
  cargo test --features laravel-rust/database-sqlite
```

- One file/target: `... cargo test --features laravel-rust/database-sqlite --test projects`
- One test: append the function name, e.g. `--test projects authenticated_owner_can_list_projects`.
- Tests read `DB_CONNECTION`/`DATABASE_URL` from the shell or `.env.testing` (fallback `.env`);
  `src/testing.rs` overrides session/cache/queue to in-memory and refreshes the database.
- PostgreSQL runs need a disposable database and a user with `CREATEDB`; tests create isolated
  numbered databases.
- `tests/*.rs` use `#[laravel::test]`, the `Application` fixture, model factories, `acting_as`, and
  `assert_database_*` helpers.

### Frontend tests

```sh
pnpm test                                   # runs resources/js/**/*.test.ts and tests/conventions/**/*.test.ts
pnpm run test:coverage                      # runs the same suites and writes coverage/frontend.lcov
node --test resources/js/widget/relay.test.ts
```

The loader tests execute `public/feedback-loader.js` in a `node:vm` fake DOM, so run them from the
repo root.

## Architecture

- Entry: `src/main.rs` → `src/lib.rs` → `app::configure()` in `src/app.rs`. That file is the wiring
  point: migrations macro (`database/migrations`), schema, session auth guard, routes, and
  middleware (it replaces default `SecurityHeaders` with `FeedbackSecurityHeaders`).
- Routes: `src/routes/{web,api,channels}.rs`; handlers: `src/http/handlers/`; models: `src/models/`;
  console commands: `src/console/`; middleware: `src/http/middleware/`.
- Migrations are Rust files discovered by the `migrations!` macro; add a new file under
  `database/migrations/`, not SQL. `database/schema/` is wired through the `schema!` macro in
  `src/app.rs` (currently empty except `.gitkeep`).
  Enforced by: node --test · `repo-structure.test.ts` (migrations are Rust files).
- Frontend: single Inertia root view `resources/views/app.html`; pages in `resources/js/pages/` are
  resolved by Inertia name (`Widget`, `Projects/Show`); aliases `@/*` → `resources/js/*`. UI
  primitives in `resources/js/components/ui/` are shadcn-vue generated (`components.json`: style
  `reka-nova`, lucide icons) — add more with the shadcn-vue CLI.
- Vue components open with `<script setup lang="ts">`; do not write `<script lang="ts" setup>`.
  Generated primitives keep the order the CLI writes, and the rule exempts them.
  Enforced by: node --test · `vue-sfc.test.ts` (Vue components open with `<script setup lang="ts">`).
- Loader: `public/feedback-loader.js` is plain JS and is embedded into the Rust binary with
  `include_str!` (`widget::loader`). It is the source and the test fixture.

## Security model (do not weaken)

- `FeedbackOrigin` middleware (`src/http/middleware/mod.rs`) requires an exact `Origin` match
  against `project_origins` rows and adds CORS headers. Feedback submissions are limited to 5/minute
  per project+IP. Widget presence updates only `project_origins.last_seen_at` and is limited to
  60/minute per project+origin; it stores no visitor data. Presence is advisory, not proof that the
  widget remains installed. Preflight only allows `POST`.
- `/embed/{id}` responses use per-project `Content-Security-Policy: frame-ancestors ...` (or
  `'none'`); `X-Frame-Options` is intentionally absent for embeds and `SAMEORIGIN` elsewhere.
- Allowed origins are stored as exact strings: scheme + host + port, no path, query, wildcard,
  trailing slash, or fragment. `localhost` and `127.0.0.1` are different origins.
- The project ID is public and not a credential; browser Origin checks cannot stop non-browser
  clients.

## Gotchas

- Editing `public/feedback-loader.js` does **not** restart the dev server: nodemon watches `src`,
  `database/{migrations,schema}`, `Cargo.toml`, `Cargo.lock`, and `.env` only, and the Rust binary
  embeds the loader at compile time. Restart the backend (`pnpm run dev:server`/`cargo run`) after
  loader edits.
- `public/build/` and `public/hot` are Vite output/dev markers (gitignored); never edit them by
  hand.
- Runtime requires PostgreSQL (`DB_CONNECTION=postgres`); SQLite is only for the documented test
  run. `storage/` and `target/` are generated and gitignored.
- `AGENTS.md`, `CLAUDE.md`, and `GEMINI.md` at the root are symlinks managed by agentsync; edit
  `.agents/AGENTS.md`, not the symlinks. Enforced by: node --test · `repo-structure.test.ts`
  (agentsync declares instruction and skills targets as symlinks).
- Historical RPI plans live in `.agents/rpi/plan/tasks/`; keep new task documents there for
  substantial non-SDD work.
- Requirements: Rust 1.99 (edition 2024), Node 22.18+/24.11+ (README recommends 24), pnpm 12.26.0.

## Testing

- Backend coverage: owner access, projects/origins, CORS/CSP framing, anonymous submissions,
  validation, rate limits, project isolation, filtering, status updates.
- Widget relay and i18n are covered by `resources/js/widget/{relay,i18n}.test.ts`.
- Run the verification order above before claiming completion; a full Postgres run is optional
  unless the change touches database-specific behavior.
