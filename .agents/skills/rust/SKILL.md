---
name: margindrop-rust
description: Use when writing or reviewing Rust, Cargo changes, Laravel adapters, PostgreSQL queries, workspace authorization, widget endpoints, or invitation and reply jobs in Margindrop.
---

# Margindrop Rust safety

## Boundaries

Keep domain decisions independent of HTTP, SQL and mail. Put I/O in
adapters. Prefer typed IDs, explicit lifecycle states, bounded inputs, and
`Result`; do not panic on input, missing data or provider failures. Enforced by: `cargo clippy` ·
`clippy::unwrap_used`, `clippy::expect_used`, `clippy::panic` (only these three). Use
reviewed primitives rather than custom cryptography. Do not introduce
first-party `unsafe` or weaken the Cargo lint. This lint does not certify
dependencies or replace a dependency review.

Derive the workspace from a verified membership, an authorized widget
origin, or a persisted job record. An ID in a request is a locator, not
authorization. Bind SQL parameters, authorize before retrieving private
data, and keep PostgreSQL scoped reads and writes in the same transaction.
Test a denial from a second workspace and context cleanup on connection reuse.

## Secrets and side effects

Do not log bearer tokens, passwords, private feedback or provider credentials.
Do not place them in job payloads. Queue a durable ID and use synthetic values
in all fixtures. Keep provider credentials and mail egress in the worker.
Claim work before provider I/O; do not hold a database transaction while
calling the provider. Record an uncertain send separately and do not retry
it blindly. A retry requires proven non-delivery or a verified provider
idempotency guarantee with the identical request. Do not change production
flags or send real mail while testing.

## Verify the change

- Use the existing formatting and strict Clippy checks. Check `Cargo.lock`
  with RustSec when dependencies change; investigate advisories and document
  decisions rather than silencing them.
- Use the existing PostgreSQL rehearsal for tenant changes. Assert success,
  a denied second workspace, a repeated request or job, and rollback where
  the changed path has side effects. Keep tests deterministic and use a fake
  provider. A local pass does not prove CI, delivery, or deployment passed.
- Do not bypass Git hooks, signing or CI gates. Fix the issue and rerun
  normally; leave publication blocked if a required check still fails.

References: [Rust Style Guide](https://doc.rust-lang.org/stable/style-guide/),
[Clippy](https://doc.rust-lang.org/stable/clippy/),
[Secure Rust Guidelines](https://anssi-fr.github.io/rust-guide/),
[RustSec](https://rustsec.org/).
