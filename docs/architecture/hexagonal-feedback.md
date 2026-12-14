# Feedback: hexagonal architecture pilot

**Decision.** Organize new work by capability first, then by domain,
application, and infrastructure. Follow the dependency direction used by
[CodelyTV's Java DDD example](https://github.com/CodelyTV/java-ddd-example)
and the Profile Tailors Spring Boot bounded contexts, not their JVM APIs.
Keep the existing Rust binary and Laravel integration. Do not copy CQRS
buses, split crates, or introduce a repository per table without a need.

## Before / after: queued reply delivery

Before, the Laravel mailer service kept the consent and lease rules, called
the provider, and opened database transactions. A test of orchestration
had to boot the application.

After, the framework queue is an inbound adapter. The application use case
claims a reply, sends it via a provider port, and finalizes that claim via
the store port. Pure domain rules decide which reply may be claimed and
which recipient is authorized. The Laravel adapter alone resolves the
legacy workspace, locks and reloads the database row, and maps stored
timestamps and outcomes. Framework model, database, HTTP, and email types
stay out of the domain and application modules.

The provider call remains outside database transactions. The worker's
serialized job, retry/lease policy, tenant checks, provider failure wording,
and deployment stay unchanged. The in-memory use-case tests verify ordering
without Laravel. The existing PostgreSQL/SQLite integration tests still
cover persisted timestamps, deduplication, and tenant scoping.

## Follow-on

Move other capabilities when a feature benefits from a clear boundary (for example feedback capture,
triage, or invitation acceptance). Put
business rules in their owning context, not a generic shared layer.
Use a port for an actual external boundary; keep data migrations and
tenant enforcement separate from module moves.
