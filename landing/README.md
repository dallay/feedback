# Margindrop marketing preview

A static Astro landing for the feedback service. Margindrop is a proposed public-facing name; the
repository, backend, and runtime configuration are unchanged.

Run with Node 24 (22.23.4 minimum):

    npm ci --ignore-scripts --prefix landing
    npm run lint --prefix landing
    npm run check --prefix landing
    npm run build --prefix landing
    npm run dev --prefix landing

The portable static output lives in landing/dist. The sample uses synthetic data and DOM state
only. It does not call the widget endpoint, persist feedback, or require the Rust service.

## Design

Software landing using Taste Skill's layout, typography, and viewport review approach. The main
visual is an illustrative reconstruction in HTML, not a screenshot of the owner application.
The visitor note and owner inbox carry the same message so the product claim is visible. A fern
field, warm paper, and acid-lime message make the transfer recognizable without stock imagery.
Existing repository font files are reused, with no external font requests.

The product is self-hosted with no public signup. The installation CTA opens the repository
guide. The embed shown in the landing is a template, not an installed widget.

## Quality checks

From the repository root, build the landing before running browser audits:

    cd landing
    ./node_modules/.bin/playwright install chromium
    npm run test:a11y
    npm run test:lighthouse

Biome checks formatting, CSS, scripts and Astro markup; `astro check` remains the type checker.
Playwright runs axe (WCAG 2.1 A/AA tags) at 390 px and 1440 px, including after a sample note is
added. It also checks keyboard operation, narrow layout, and the no-JavaScript fallback.
Automated checks are not a full accessibility audit.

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
   secret. Follow [Cloudflare's CI guide](https://developers.cloudflare.com/pages/how-to/use-direct-upload-with-continuous-integration/);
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

The landing only displays text. It never loads the configured script, and the example intentionally
uses a placeholder project ID. The dashboard supplies each installable snippet. If already
installed widgets must survive a backend migration, keep their public loader origin stable and
change where it routes rather than only updating this marketing example.
