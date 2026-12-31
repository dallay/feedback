<!-- markdownlint-disable MD041 -->
<div align="center">

# Feedback

**Receive and organize anonymous feedback from a private inbox for website owners.**

[![CI status](https://img.shields.io/github/actions/workflow/status/dallay/feedback/ci.yml?branch=main&label=CI)](https://github.com/dallay/feedback/actions/workflows/ci.yml)
[![MIT license](https://img.shields.io/github/license/dallay/feedback)](LICENSE.md)

</div>
<!-- markdownlint-enable MD041 -->

Feedback lets you install a per-project widget on authorized sites. Visitors send feedback without creating an account, and the owner reviews it in a private dashboard.

## See Margindrop in action

[![Watch the 42-second Margindrop demo: a visitor reports a bug without signing in](demo/margindrop-demo-poster.jpg)](demo/margindrop-demo-landing.mp4)

[Watch the product demo (42 seconds)](demo/margindrop-demo-landing.mp4) · [Try it in your browser](https://feedback.profiletailors.com/#try)

The video follows a report from an embedded widget to a private inbox. The interactive demo does not need an account or save your submission.

## Contents

- [Features](#features)
- [Architecture](#architecture)
- [Quick start](#quick-start)
- [Install the widget](#install-the-widget)
- [Try the demo](#try-the-demo)
- [Email replies](#email-replies)
- [Security and limits](#security-and-limits)
- [Development and tests](#development-and-tests)
- [Deployment](#deployment)
- [Documentation](#documentation)
- [License](#license)

## Features

| Capability | Description |
| --- | --- |
| Per-project widget | Receives anonymous feedback from the web origins authorized for each project. |
| Private inbox | Organizes feedback by project, category, and status. |
| Categories | Classifies submissions as `Bug`, `Feature request`, `Question`, or `Praise`. |
| Customization | Configure labels in English and Spanish, colors, position, and widget width. |
| Manual replies | Preview and approve every email reply from the dashboard; no automatic replies are sent. |
| Optional webhooks | Sends signed per-project events without including the feedback text or the visitor's email. |

## Architecture

| Component | Technology |
| --- | --- |
| Application and API | Rust with `laravel-rust` |
| Owner dashboard | Vue 3 and Inertia.js |
| Runtime database | PostgreSQL |
| Widget | Loader script and iframe served by the application |
| Marketing site | Standalone Astro site in `landing/`; not served by the Rust application |

The application and `landing/` are separate pnpm projects. Each keeps its own `pnpm-workspace.yaml` and lockfile. Install dependencies from the matching project directory.

## Quick start

### Requirements

- Rust 1.99 or later.
- Node.js 24 and pnpm 12.26.0.
- PostgreSQL to run the application.

### Start local PostgreSQL

Start the development database from the repository root:

```sh
docker compose up -d
```

The Compose file starts only PostgreSQL and binds it to `127.0.0.1:5432`. Its named volume keeps database data when you stop the container with `docker compose down`. The local development credentials are `postgres` / `postgres`; do not use them in production. Set `DATABASE_URL=postgres://postgres:postgres@127.0.0.1:5432/feedback` in `.env`.

### Set up the application

1. Copy `.env.example` to `.env` and configure `APP_URL`. The example `DATABASE_URL` connects to the local Compose database.
2. Generate the application key, run the migrations, and create the first owner account:

   ```sh
   cargo run -- key:generate
   cargo run -- migrate
   cargo run -- owner:provision
   ```

   `owner:provision` prompts for the account details and password. There is no public signup and no default credentials. If an account password is forgotten or leaked, the operator can rotate it with `cargo run -- user:reset-password`, which also revokes that account's stored sessions when `SESSION_DRIVER=database` (with another driver it warns that existing sessions survive); there is no self-service reset yet.

3. Install dependencies and start the application, the queue worker, and Vite:

   ```sh
   corepack enable
   pnpm install --frozen-lockfile
   pnpm dev
   ```

After provisioning the owner, you can add two sample projects and six synthetic feedback entries:

```sh
cargo run -- db:seed local_demo
```

The seeder is safe to run more than once. It does not create an owner account. For manual use, it requires `APP_ENV=local` and a loopback PostgreSQL database; automated tests can use the documented isolated SQLite database. The sample origins use the reserved `.test` domain.

## Install the widget

1. Sign in and create a project.
2. Register the site's exact origin, including the scheme and the port if it is not the default. Do not include paths, parameters, wildcards, or fragments.
3. Copy the snippet generated for the project and add it to the site's page:

   ```html
   <script src="https://feedback.example.com/feedback-loader.js" data-project-id="PROJECT_ID" async></script>
   ```

To pin the language, add `data-locale="es"` or `data-locale="en"`. Without a valid preference, the widget uses the browser's first supported language and falls back to English when it finds none.

To opt into a taller message field, add `data-composer="roomy"` to the same script. The default field size is unchanged when this attribute is omitted, and the form remains scrollable on short screens.

## Try the demo

Complete the [quick start](#quick-start) and keep the application running. Then:

1. Run `pnpm run demo` from the repository root and use the URL the server prints.
2. Add that exact origin to the project's allowed origins. `localhost` and `127.0.0.1` are different origins.
3. In the `demo/` pages, replace `data-project-id="1"` with your project ID and set the script's `src` attribute to the application's `APP_URL`.
4. Open the demo in the browser, send a test submission, and confirm it appears in the dashboard.

Do not open the demo with a `file://` URL: the browser will not recognize it as an allowed HTTP origin.

## Email replies

The example configuration uses `MAIL_MAILER=log` and does not send mail to an external provider. To use Resend, configure these values in `.env`:

```dotenv
MAIL_MAILER=resend
RESEND_API_KEY=your-resend-api-key
MAIL_FROM_ADDRESS=feedback@example.com
MAIL_FROM_NAME="Feedback"
QUEUE_CONNECTION=database
```

The owner must preview and explicitly send each reply. Submissions and status changes do not generate automatic email. Keep the queue worker running; `pnpm dev` starts it together with the application. If provider acceptance cannot be confirmed, the reply is marked as failed and is not resent automatically.

## Security and limits

- The project ID is public and is not a credential.
- The application validates the browser's exact origin and rate-limits submissions. `Origin` checks do not stop non-browser clients from spoofing that header.

- There is no public signup and no default account. The initial owner is created with `cargo run -- owner:provision`.
- Webhooks include event metadata, identifiers, category, and statuses; they do not include the feedback text, the visitor's email, or replay context.

### Spam verification for the widget (required in production)

Use a **managed Cloudflare Turnstile** widget restricted to the hostname in Margindrop's
`APP_URL` (the hostname serving the iframe, not the websites embedding it). Set
`WIDGET_TURNSTILE_SITE_KEY` and inject `WIDGET_TURNSTILE_SECRET` from your deployment's secret
store into every web replica. Setting only one fails closed. With both empty the widget also
fails closed when `APP_ENV=production` (the default), so a forgotten variable cannot silently
leave the public endpoint unverified; set `WIDGET_TURNSTILE_ALLOW_DISABLED=true` only as an
explicit opt-out for local trials, accepting that rate limits are then the only spam defense.
Submissions are additionally rate-limited per project across all client IPs
(`WIDGET_FEEDBACK_PROJECT_HOURLY_LIMIT`, default 60): a replenishing hourly
allowance with an initial burst, not a strict fixed-window counter, so the
sustained rate is bounded while short bursts above the hourly average can pass
once allowance has refilled.

The challenge runs on **Send**, not when reading or opening the panel. Siteverify checks the
proof, iframe hostname and `widget_feedback` action before feedback is saved. The token is
not stored with the message. An atomic, expiring SHA-256 digest in the cache prevents reuse;
use a shared database or Redis cache for multiple web replicas. Origin checks and submission
rate limits still apply. The challenge receives no feedback text, email, or page context.

Web replicas need DNS and outbound HTTPS to `challenges.cloudflare.com`. Before enabling
on the production Swarm, provision controlled egress for both web replicas (their default
overlay is internal) and validate on staging. If a reverse proxy defines additional CSP
directives, allow `https://challenges.cloudflare.com` in the iframe response's
`script-src` and `frame-src`. Never publish the secret or add the dummy test keys to production.

First deploy the new image to all web replicas with
`WIDGET_TURNSTILE_ALLOW_DISABLED=true`. Once the last replica serves the updated loader, wait
at least 300 seconds (or the configured edge cache lifetime if longer), then set the keys and
remove the opt-out on all replicas. Anyone with an embedding page already open must reload it
after that wait to fetch the new loader before submitting.

See [Cloudflare's server-side validation guide](https://developers.cloudflare.com/turnstile/get-started/server-side-validation/).

## Development and tests

Install `just` separately to use the repository recipes. `just --list` shows the full list.

The pre-commit hook validates staged Markdown files at the root, in `docs/`, and `README.md` files. To run the linter manually, use `pnpm run lint:markdown`.

| Command | Action |
| --- | --- |
| `just dev` | Starts the application, the queue worker, and Vite. |
| `just test` | Runs the backend tests with SQLite and the frontend tests. |
| `just format-check` | Checks Rust formatting. |
| `just clippy` | Runs Clippy without allowing warnings. |
| `just types` | Checks Vue and TypeScript types. |
| `just build` | Builds the production frontend. |

GitHub Actions runs CI on pull requests and on changes landing on `main`. The workflow checks the backend, the frontend, formatting, types, and the build.

## Deployment

See the [production deployment guide](deploy/production/README.md) for Dokploy deployment, container images, and operational procedures. The Astro landing is deployed separately; see its [landing guide](landing/README.md).

## Documentation

- [ADR index](docs/adr/README.md): architecture decisions and their statuses.
- [Hexagonal architecture](docs/architecture/hexagonal-feedback.md): boundaries defined for the reply-delivery pilot.
- [Webhooks](docs/webhooks.md): events, signatures, and delivery controls.
- [Workspace tenancy](docs/workspace-tenancy.md): tenant architecture and rollout status; workspace tenancy and invitations are active in production while database-level controls such as PostgreSQL RLS remain pending.
- [Personal workspace onboarding](docs/personal-workspace.md): canonical specification for automatic personal workspace creation during new-account invitation enrollment.
- [Deployment guide](deploy/production/README.md): production deployment and operations.
- [Landing guide](landing/README.md): development and publishing of the standalone Astro site.

## License

Feedback is distributed under the [MIT license](LICENSE.md).
