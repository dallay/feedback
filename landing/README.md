# Margindrop marketing preview

A static Astro landing for the feedback service. Margindrop is a proposed public-facing name; the
repository, backend, and runtime configuration are unchanged.

Run with Node 24 (22.23.4 minimum):

    cd landing
    pnpm install --frozen-lockfile
    pnpm run lint
    pnpm run check
    pnpm run build
    pnpm run dev

The portable static output lives in landing/dist. The sample uses synthetic data and DOM state
only. It does not call the widget endpoint, persist feedback, or require the Rust service.

## Design

Software landing using Taste Skill's layout, typography, and viewport review approach. The main
visual is an illustrative reconstruction in HTML, not a screenshot of the owner application.
The visitor note and owner inbox carry the same message so the product claim is visible. A fern
field, warm paper, and acid-lime message make the transfer recognizable without stock imagery.
Existing repository font files are reused, with no external font requests.
Enforced by: node --test · `repo-structure.test.ts` (the landing site ships its own fonts).

The product is self-hosted with no public signup. The primary installation CTA opens the Docker
Compose quickstart; the source-build guide remains available as an alternative. Provider links use
a Render Blueprint or provider-specific setup guides. The embed shown in the landing is a
template, not an installed widget.

## Quality checks

From the repository root, build the landing before running browser audits:

    cd landing
    pnpm exec playwright install chromium
    pnpm run test:a11y
    pnpm run test:lighthouse

Biome checks formatting, CSS, scripts and Astro markup; `astro check` remains the type checker.
Playwright runs axe (WCAG 2.1 A/AA tags) at 390 px and 1440 px, including after a sample note is
added. It also checks keyboard operation, narrow layout, the no-JavaScript fallback, privacy
content and analytics consent. A configured analytics build verifies that the tracker is not loaded
until acceptance and remains off after rejection. Automated checks are not a full accessibility
audit.

Lighthouse CI audits the local static build in Chrome using three mobile runs. The gate requires
a median performance score of at least 95, median cumulative layout shift of at most 0.02, and
accessibility, best practices, and SEO scores of 100 in all three runs. Reports are kept as
GitHub Actions artifacts and are not uploaded to a public report host.

## Production deployment

GitHub Actions is the only publisher. The **Landing** workflow builds and verifies the Astro site
on pull requests and on relevant pushes to `main`. It can also be started manually from `main`.
The deployment job sends the exact verified `landing/dist` artifact to Cloudflare Pages. No Rust
service, API, database or production credentials are used by the build or the PR checks.

One-time setup:

1. Create a dedicated Cloudflare Pages **Direct Upload** project with production branch `main`.
   Do not enable a second deployment integration.
2. Create the GitHub environment `landing-production` and restrict it to `main`. Add
   `CLOUDFLARE_ACCOUNT_ID` as an environment variable and `CLOUDFLARE_API_TOKEN` as an environment
   secret.
   Follow [Cloudflare's CI guide](https://developers.cloudflare.com/pages/how-to/use-direct-upload-with-continuous-integration/);
   the token only needs **Cloudflare Pages: Edit** on the chosen account, not DNS permissions.
3. Set the repository Actions variable `LANDING_PAGES_PROJECT` to the project name to enable
   production deployment. If it is unset, CI still verifies and packages the site.
4. Run **Landing** on `main`. After the production deployment passes its smoke checks, add the
   agreed subdomain in the Pages project's **Custom domains** section. Verify its TLS and the
   response through the actual domain. Keep the existing wildcard DNS and unrelated hosts intact.

Rollback from **Deployments** in the Pages project. Let a corrected commit pass **Landing** before
publishing again. Remove `LANDING_PAGES_PROJECT` if automated production deployment must stop.

## Change the widget example without redeploying

After the widget application is live, create a Cloudflare **Response Header Transform Rule**
scoped to the public landing hostname, its root path, and the `HEAD` method:

    (http.host eq "feedback.profiletailors.com" and http.request.uri.path eq "/" and http.request.method eq "HEAD")

Set the static response header `X-Margindrop-Widget-Origin` to the verified HTTPS origin of the
widget application (not the Pages host and not a URL path). To check or change it later, edit only
the value in that rule and inspect `curl -fsSI https://feedback.profiletailors.com/`. The page
picks it up on reload without a rebuild. Remove the header to revert to the generic template.
Do not enable it until the application actually serves `/feedback-loader.js`.

On `https://feedback.profiletailors.com` only, setting the header to
`https://margindrop.profiletailors.com` also enables the live widget for the landing's public
project (ID 1). Allow the exact landing origin in that project before enabling it. An arbitrary
header value can update the example text but cannot select an executable source. Remove the header
to disable the live button without rebuilding. Its appearance can be changed in the project
dashboard; the in-page sample remains local and does not send feedback.

The installation example intentionally uses a placeholder project ID. The dashboard supplies each
installable snippet. To migrate the application without replacing installed snippets, keep the
public loader origin stable and change where it routes.

## Ahrefs Web Analytics

Production builds can set the public, project-specific Ahrefs identifiers with GitHub Actions
variables `LANDING_AHREFS_KEY` and `LANDING_AHREFS_VERIFICATION`. They appear in generated HTML
and must not be API credentials. Astro declares both as optional public strings in `env.schema`
and exposes them through `astro:env/client`. If `AHREFS_KEY` is configured, the homepage and
privacy page show a consent control; the analytics script loads only after explicit acceptance.
The accept/reject choice is stored in browser local storage and can be changed through “Privacy
settings.” Without `AHREFS_KEY`, the site emits no analytics control or analytics script. The
authenticated application, feedback widget and 404 page do not contain this component. Check
installation in the Ahrefs Dashboard after the Cloudflare Pages deployment.

## Public product changelog

Write each published update once per locale in
`src/content/changelog/{en,es}/`. Match the entry ID, release version, date, and
category across both translations. Describe what changed for the person using
Margindrop rather than copying the generated technical log. Use a sanitized
capture of an actual feature with sample data when it explains the change.
Enforced by: node --test · `repo-structure.test.ts` (changelog entries match across locales).

The two static chronology pages and `/changelog.json` / `/es/changelog.json`
come from the same collection. The JSON contract exposes stable IDs, plain-text
summaries, and anchored URLs for future use in the app. Preview and release
rollouts are separate; don't describe a feature as available on the hosted
instance until that deployment is verified.

### Managed analytics

The static Pages response sets a script allowlist in `public/_headers`.
The allowlist blocks Cloudflare's auto-injected Analytics beacon while allowing
the first-party bundles, the Margindrop widget, and the Ahrefs script that the
landing loads only after consent. Keep Pages Web Analytics disabled for this
project when possible. After deployment, verify the CSP header and check network
requests on the canonical domain before and after consent.
