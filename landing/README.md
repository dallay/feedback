# Margindrop marketing preview

A static Astro landing for the feedback service. Margindrop is a proposed public-facing name; the
repository, backend, and runtime configuration are unchanged.

Run with Node 24 (22.23.4 minimum):

    npm ci --prefix landing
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
