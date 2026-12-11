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
guide; example configuration intentionally points to a reserved placeholder host.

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
GitHub Actions artifacts; nothing is deployed or uploaded to a public report host.
