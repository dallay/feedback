# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users

- Site owner: creates projects, registers the allowed website origins, installs the widget, and reviews feedback in a private dashboard.
- Site visitor: sends anonymous feedback from the embedded widget, without creating an account.

## Product Purpose

Feedback is an owner-operated feedback inbox. It collects anonymous comments from visitors of registered sites and lets the owner review them from a private application.

## Positioning

No comparative positioning is confirmed in the reviewed documentation. The known mechanism is a project widget that loads an iframe on the host site and sends anonymous comments to the owner's inbox. Comparative advantages must not be invented.

## Operating Context

- The owner signs in to the dashboard with session authentication; there is no public signup and no default user.
- The owner creates a project and registers the exact origins of the sites where the widget will be installed.
- Visitors send feedback from those sites. The owner reviews entries in the global inbox or on the project page.
- The application and the queue run locally with the commands described in `README.md`; `pnpm run demo` serves separate static pages to test the integration.

## Capabilities and Constraints

- The widget is anonymous and lets visitors classify feedback as Bug, Feature request, Question, or Praise. The owner can filter by category and status.
- The allowed origin must match exactly and include scheme, host, and port when applicable. Paths, queries, wildcards, and fragments are not accepted. `localhost` and `127.0.0.1` are different origins.
- The project ID is public and is not a credential. The `Origin` check does not prevent non-browser clients from forging the header.
- Submissions have input validation and a rate limit of five requests per minute per project and IP.
- The loader and widget text support English and Spanish; the dashboard starts in English.
- The authentication flow, exact-origin control, and abuse limits must not be changed as part of demo design work.

## Evidence on Hand

- The product documentation and integration flow are in `README.md` and `.agents/AGENTS.md`.
- The capabilities and constraints above are reflected in the repository's loader and backend.
- There are no testimonials, adoption metrics, approved customers, or verified comparative claims in the reviewed documentation. They must not be invented.
- `demo/index.html` and `demo/marea.html` are demonstration pages, not evidence of customers or real usage.
