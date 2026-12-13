# Feedback System

An owner-operated feedback inbox. The owner creates projects, registers exact website origins, embeds a project-scoped iframe widget, and reviews submissions in a private dashboard.

The standalone Astro marketing preview is in [landing/](landing/README.md). It is not served by the Rust app.

## Requirements

- Rust 1.99 or later.
- Node.js 24 and pnpm 12.26.0, pinned in `packageManager`.
- PostgreSQL for application runtime.

The app and `landing/` are separate pnpm projects. Each keeps its own `pnpm-workspace.yaml` and `pnpm-lock.yaml`; install from the matching project directory.

## Local setup

1. Copy `.env.example` to `.env`.
2. Set `APP_URL` to the application's URL and configure `DB_CONNECTION=postgres` and `DATABASE_URL` for an available PostgreSQL database. The example uses `postgres://postgres@127.0.0.1/feedback`.
3. Generate an application key and run database migrations:

   ```sh
   cargo run -- key:generate
   cargo run -- migrate
   ```

4. Create the first owner account:

   ```sh
   cargo run -- owner:provision
   ```

   The command prompts for the owner name and email. It reads the password without echoing it, asks for confirmation, and refuses to create another owner when a user already exists. The application has no public signup route or default credentials.

5. Install frontend dependencies and start the application, queue worker, and Vite development server:

   ```sh
   corepack enable
   pnpm install --frozen-lockfile
   pnpm dev
   ```

## Respuestas por email

Los visitantes pueden solicitar una respuesta por email al ingresar una dirección y marcar la casilla de consentimiento. El owner debe previsualizar y enviar cada respuesta de forma explícita desde el detalle privado del feedback. Ni los envíos de feedback ni los cambios de estado generan correos automáticos.

Delivery is attempted at most once per approved reply. If provider acceptance cannot be confirmed,
the reply is marked failed and is not resent automatically. Check the provider before manually
creating another reply.

La configuración de ejemplo usa `MAIL_MAILER=log`, que no entrega correos a un proveedor externo. Para enviar respuestas con Resend, configura estos valores en `.env`:

```dotenv
MAIL_MAILER=resend
RESEND_API_KEY=your-resend-api-key
MAIL_FROM_ADDRESS=feedback@example.com
MAIL_FROM_NAME="Feedback"
QUEUE_CONNECTION=database
```

Mantén el worker de cola activo para que envíe las respuestas y actualice su estado. `pnpm dev` inicia el worker junto con la aplicación y Vite; para ejecutarlo por separado, usa `pnpm run dev:queue`.

## Development tools

Install `just` separately, then run `just setup` to install the pinned pnpm dependencies and configure the Lefthook Git hooks. Lefthook's approved install script sets up hooks locally; `just setup` also calls `pnpm run hooks:install` explicitly.

Renovate tracks both pnpm lockfiles and the exact `packageManager` pin. Routine dependency updates retain the three-day release-age policy; vulnerability alerts remain immediate.

Run `just --list` to see the available recipes. Common commands include `just dev`, `just demo`, `just format-check`, `just frontend-check`, `just test`, and `just build`. `just test` runs the SQLite-backed Rust suite followed by the frontend tests; `just clippy` and `just types` run Clippy and the TypeScript/Vue type check.

The pre-commit hook checks Rust formatting and compilation, runs Vite Plus checks on staged app files, and runs Biome only on staged files in `landing/`. The pre-push hook runs Clippy, the SQLite backend tests, frontend tests, and type checks. Run either hook manually with `pnpm exec lefthook run pre-commit` or `pnpm exec lefthook run pre-push`.

The generated shadcn-vue components are checked in. To generate or add a component, run the CLI on demand (for example, `pnpm dlx shadcn-vue@2.9.0 add <component>`); it is not installed for normal builds or CI.

## Embed a project

1. Sign in and create a project.
2. Add each exact website origin, including its scheme and any non-default port. Do not include a path, query, wildcard, or fragment.
3. Copy the project snippet and add it to the host page:

   ```html
   <script src="https://feedback.example.com/feedback-loader.js" data-project-id="PROJECT_ID" async></script>
   ```

To set the widget language, add `data-locale="es"` or `data-locale="en"` to the script. Without a valid override, the loader uses the first supported English or Spanish browser language and falls back to English. The owner app starts in English and saves the EN/ES selection in browser storage.

Visitors choose a feedback category (Bug, Feature request, Question, or Praise) before submitting. The owner can filter by category and status in the global inbox or within a project. Older widget submissions without a category remain visible as uncategorized.

The project ID is public and is not a credential. The loader hosts the iframe on this application and sends submissions from the host page so the browser's exact `Origin` can be checked against the project allowlist. The iframe response uses the same allowlist in its `frame-ancestors` policy. Browser Origin checks do not prevent non-browser clients from forging the header; input validation and rate limits reduce abuse but do not make the identifier secret.

## Personalizar la apariencia del widget

1. Inicia sesión, abre el proyecto y usa la sección **Apariencia del widget**.
2. Configura las etiquetas del botón en inglés y español, sus colores, el radio de las esquinas y una de las cuatro posiciones disponibles.
3. Configura los colores del panel y un ancho entre 320 y 520 píxeles. En pantallas pequeñas, el ancho se limita al espacio disponible.
4. Revisa la vista previa y selecciona **Guardar apariencia**.

Las etiquetas vacías conservan el texto traducido del botón. Si no seleccionas colores para el panel, el widget mantiene sus colores del tema actual. Los fragmentos instalados recogen los ajustes guardados cuando vuelven a cargar el widget; no es necesario modificarlos.

## Try the local demo

Use the gallery in `demo/index.html` to open five standalone English websites and see the widget in different contexts. Complete [Local setup](#local-setup) first and keep the application running.

1. From the project root, start the demo server:

   ```sh
   pnpm run demo
   ```

   The server selects an available port starting at `8080`. Use the URL it prints under `Available on` in the following steps.

2. Sign in to the dashboard, then create or open the project you want to test. Add the exact origin printed by the demo server to the project's allowed origins. For example:

   ```text
   http://127.0.0.1:<port>
   ```

   Replace `<port>` with the port shown by the server. The scheme, hostname, and port must match. Do not add a path or trailing slash. `localhost` and `127.0.0.1` are different origins.

3. In each of the five demo pages (`demo/marea.html`, `demo/shop.html`, `demo/portfolio.html`, `demo/studio.html`, and `demo/fieldnotes.html`), replace `data-project-id="1"` with your project's numeric ID. Set each script's `src` to your application's `APP_URL`; the `.env.example` default is `http://localhost:8000`.
4. Open the URL printed by the server (for example, `http://127.0.0.1:8080/`) in your browser and choose a demo. All five pages share this origin, so add it to the allowed origins once. Click the feedback button, submit a test message, then confirm it appears in the project's dashboard.

Do not open a demo directly as a `file://` URL. The browser will not treat that as the allowed HTTP origin, so the widget will not load. The loader URL (`APP_URL`) and the demo's allowed origin are different values: the loader points to the Feedback application, while the allowed origin is the URL printed by `pnpm run demo`.

## Verification

The test application reads `DB_CONNECTION` and `DATABASE_URL` from the shell or `.env.testing` (or `.env` when `.env.testing` is absent). Run the backend tests with SQLite:

```sh
DB_CONNECTION=sqlite DATABASE_URL='sqlite://storage/app/test.sqlite?mode=rwc' cargo test --features laravel-rust/database-sqlite
pnpm test
pnpm run types:check
pnpm run build
```

To run the Rust suite against PostgreSQL, set `DB_CONNECTION=postgres` and `DATABASE_URL` to a disposable test database URL. The PostgreSQL user needs permission to create databases; `refresh_database()` creates isolated numbered databases for tests.

The Rust suite covers owner access, project and origin management, CORS and framing, anonymous submissions, validation, per-project rate limits, project isolation, filtering, and status changes.

## CI and cross-origin smoke test

GitHub Actions runs on pull requests and pushes to `main`. The workflow tests the release helpers with simulated GitHub and registry responses, then runs Rust formatting and lint checks, lint and formatting for the Playwright test/configuration, the project-wide Vue type check, frontend tests and build, the Rust suite against a temporary PostgreSQL service, and a Playwright smoke test. A separate job also builds the production container and checks that `/up` and `/login` return HTTP 200. Playwright submits feedback from an allowed website origin, verifies the entry in the signed-in owner inbox, and confirms that a different origin cannot submit. The test account and messages are synthetic; Playwright traces are uploaded only when the workflow fails.

Both CI workflows install with the exact pnpm version and frozen lockfile, cache the pnpm store, run `pnpm audit --audit-level high`, and upload a CycloneDX SBOM generated from the matching lockfile. High and critical findings fail CI; lower-severity findings remain visible, and Renovate continues to alert immediately at every severity. Only reviewed dependency build scripts are allowed. The app workflow runs Playwright through `pnpm exec` and generates LCOV reports for Rust and frontend tests for Codecov. A separate upload job uses GitHub Actions OIDC only for pushes and pull requests from this repository; fork pull requests do not receive OIDC permissions. Codecov coverage statuses are informational until the project has an established baseline. SonarCloud continues to use the repository's existing automatic analysis; a CI scanner is not added because SonarCloud does not support running both analysis modes at once, and automatic analysis does not import coverage reports.

To run the browser smoke test locally, use a disposable PostgreSQL database. The example creates a synthetic owner, project, and allowed origin in the selected database:

```sh
pnpm install --frozen-lockfile
export APP_ENV=testing
export APP_KEY='base64:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA='
export APP_URL=http://127.0.0.1:8000
export SERVER_PORT=8000
export DB_CONNECTION=postgres
export DATABASE_URL='postgres://postgres:postgres@127.0.0.1:5432/feedback_test'
export SESSION_DRIVER=memory
export CACHE_STORE=memory
export QUEUE_CONNECTION=sync
cargo run -- migrate
export E2E_PROJECT_ID="$(cargo run --quiet -- ci:seed-widget)"
pnpm run build
pnpm exec playwright install chromium
pnpm run test:e2e
```

The Playwright configuration starts the app and loopback-only host pages on ports `4173` and `4174`; only `4173` is allowed for the project. The selected database must be disposable because the seed command adds an owner and project.

## Distribución de contenedores

Release Please prepara un release a partir de commits convencionales después de que CI termine correctamente para un `push` a `main`. Cuando se publica el GitHub Release, el flujo espera hasta 45 minutos por una CI exitosa del SHA exacto del tag; si CI falla o no termina dentro del plazo, no publica imágenes. Después construye las imágenes `linux/amd64` y `linux/arm64`. Solo publica en GHCR y Docker Hub cuando `RELEASE_PUBLICATION_ENABLED` tiene exactamente el valor `true`, respetando mayúsculas y minúsculas.

- GHCR: `ghcr.io/dallay/feedback:<versión>`.
- Docker Hub: `<DOCKERHUB_USERNAME>/feedback:<versión>`.
- `latest` apunta a la versión estable más alta con imágenes de igual digest en ambos registros. La actualización se serializa, falla ante errores de inspección o digests distintos, y promueve el digest verificado en vez de resolver de nuevo un tag mutable. Solo retrocede a una versión anterior cuando confirma que falta una imagen de una versión posterior.

Antes de activar la publicación, configura estos secretos de GitHub Actions: `APP_ID`, `APP_PRIVATE_KEY`, `DOCKERHUB_USERNAME` y `DOCKERHUB_TOKEN`. Después configura la variable de repositorio `RELEASE_PUBLICATION_ENABLED` con el valor `true`. `GITHUB_TOKEN` se entrega automáticamente a GitHub Actions para publicar en GHCR. Haz pública la imagen de GHCR después de la primera publicación si GitHub la crea con visibilidad privada.

Para repetir la publicación de un release existente, ejecuta el workflow **Release** manualmente con su tag `vX.Y.Z`. El workflow vuelve a verificar el commit y espera una CI exitosa para ese SHA exacto. Después de publicar la versión, calcula de nuevo cuál es la versión estable más alta disponible en ambos registros antes de actualizar `latest`.

### Install the owner app

In a browser that supports installing web apps, open your Margindrop instance and use its
**Install** or **Add to Home Screen** action. The app opens the owner inbox in a standalone window;
the same sign-in gate applies. The manifest is on the application origin, not the public marketing
site or the embedded widget. No service worker, offline inbox cache, or push notifications are
registered: use the app online.
