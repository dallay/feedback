# Feedback: hexagonal architecture pilot

**Decision.** Organize new work by capability first, then by domain,
application, and infrastructure. Follow the dependency direction used by
[CodelyTV's Java DDD example](https://github.com/CodelyTV/java-ddd-example)
and the Profile Tailors Spring Boot bounded contexts, not their JVM APIs.
Keep the existing Rust binary and Laravel integration. Do not copy CQRS
buses, split crates, or introduce a repository per table without a need.

Consulta los [diagramas de los flujos de ingreso y entrega](feedback-flows.md) para seguir las rutas de ejecución.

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

## Before / after: widget feedback intake

```text
Before: Widget HTTP → validation + workspace transaction + feedback + delivery record → queue
After:  Widget HTTP → SubmitFeedback → FeedbackIntakeStore → Laravel adapter
                          ↓                                      ↓
                     domain rules                    workspace transaction → queue
```

The HTTP adapter keeps request decoding, verified origin lookup, and status
mapping. The use case owns the submission rules and calls its persistence port.
The Laravel adapter rechecks the exact origin in the workspace transaction,
persists feedback and any delivery record together, and dispatches only after
commit. Clients cannot supply a workspace ID. No route, schema, rate limit,
queue payload, or response contract changes.

Run `python3 scripts/check-feedback-boundaries.py` to verify the entry point
and guard the feedback domain/application against direct framework dependencies.
Enforced by: `python3 scripts/check-feedback-boundaries.py` (folder and flat capability modules).
The framework-free unit tests check normalization, validation and store errors;
the existing HTTP and PostgreSQL suites cover the integration and tenant scope.

## Before / after: inbox status changes

```text
Before: Inbox HTTP → status rule + transaction + history + delivery record → queue
After:  Inbox HTTP → ChangeStatus → FeedbackStatusStore → Laravel adapter
                         ↓                                      ↓
                     domain state                   scoped transaction → queue
```

The HTTP adapter validates the typed status and supplies the workspace from
the authenticated membership. The persistence adapter preserves the scoped
project lookup, locked prior state, three transaction attempts, and atomic
status/history/delivery write. It dispatches only after commit; repeated status
changes still produce no timeline entry or delivery. The boundary check covers
both feedback write entry points, and the PostgreSQL tests exercise concurrent
transitions, isolation, and rollback when history or delivery persistence fails.

## Before / after: private notes and issue links

```text
Before: Inbox HTTP → workspace transaction + note / link validation + write
After:  Inbox HTTP → AnnotateFeedback → FeedbackAnnotationStore → Laravel adapter
                              ↓                                       ↓
                        domain validation                  authorized project transaction
```

The membership still comes from the authenticated account. The store resolves
the requested report inside the authorized project before invoking validation;
a request targeting the wrong project continues to return not found even when
the edit is invalid. The domain owns note trimming and the GitHub/Linear URL
policy. The adapter only persists the validated edit and maps its errors to the
existing form messages. No external URL fetch, webhook or email is introduced.

## Before / after: duplicate grouping

```text
Before: Inbox HTTP → workspace transaction + project lock + topology rules + write
After:  Inbox HTTP → duplicate use cases → DuplicateStore → scoped Laravel transaction
                            ↓                               project → canonical → related
                         domain rules
```

Project locking still serializes grouping within a workspace. The adapter
checks current parent/child state under that lock before writing; self-groups,
nested groups and unrelated unlinks retain their existing conflict responses.
The randomized order of competing requests is irrelevant: the PostgreSQL
regression expects exactly one winner, not a particular winner.

## Before / after: scheduling a visitor reply

```text
Before: Inbox HTTP → scoped consent check + reply write → queue
After:  Inbox HTTP → ScheduleReply → transactional store → committed job identity
                          ↓                                        ↓
                      domain rules                             queue port
```

The membership still comes from the authenticated account and the store resolves
the same scoped project and report before validation. Only explicit visitor
consent and a nonempty address allow a write. Repeating the request recovers the
same queued reply ID after an interrupted dispatch; an already finished reply
does not enqueue again. Queue I/O runs only after the store commits and receives
only the reply/workspace IDs. The delivery worker rechecks consent as before.
Both the preview and the stored reply use the same domain subject function.

## Before / after: private report detail

```text
Before: Inbox HTTP → scoped queries + duplicate count + reply preview
After:  Inbox HTTP → LoadFeedbackDetail → scoped reader → Laravel queries
                            ↓
                     count and reply policy
```

The HTTP adapter keeps authenticated membership and Inertia prop mapping.
The reader still selects the report, its canonical group, notes, status history
and replies in the same workspace transaction. Related reports expose only their
summary. The application calculates the group size and uses the same recipient
policy as reply scheduling; no request, page prop or database schema changes.

## Before / after: dashboard read

```text
Before: Dashboard HTTP → parse filters + workspace SQL + metrics + pagination
After:  Dashboard HTTP → LoadDashboard → scoped Laravel reader
                             ↓
                       filter and range policy
```

The HTTP adapter keeps workspace selection, the session and Inertia prop names.
The read adapter keeps workspace-wide metrics independent of the filtered inbox.
Dashboard and project detail reuse the same inbox filter and ordered pagination
against their own authorized project scopes. The SQL aggregation and time
boundaries do not change.

## Before / after: project reads

```text
Before: Projects HTTP → workspace queries + inbox + owner webhook history
After:  Projects HTTP → scoped project reader → Laravel queries
                               ↓
                    optional owner-only history after scoped project lookup
```

The HTTP boundary keeps membership, page props and one-time session flash.
The project reader owns workspace-scoped queries. The application cannot ask
for webhook history before a successful project read, and skips that history
entirely for members. The delivery projection still excludes secret ciphertext
and internal identifiers, and retains independent pagination for failed deliveries.

## Before / after: project creation and allowed origins

```text
Before: Projects HTTP → validate origin + workspace transaction + writes
After:  Projects HTTP → project/origin use cases → scoped Laravel store
                                      ↓
                               exact-origin rule
```

The HTTP boundary still checks for a workspace owner before handling a write.
The project and its first origin are created in one transaction. Allowing an
existing origin still does nothing, and an inaccessible project remains not
found even if the submitted origin is invalid. The adapter scopes removal
against the requested project. No validation message or redirect changes.

## Before / after: widget appearance writes

```text
Before: Projects HTTP → validate appearance + workspace lookup + save
After:  Projects HTTP → SaveWidgetAppearance → scoped Laravel store
                                      ↓
                             framework-free rules
```

The HTTP boundary still checks workspace ownership and maps all field errors
to the existing form messages. The scoped store verifies the project before
reporting those errors; an unknown project remains not found. A valid draft
retains optional panel values, normalizes empty button labels, and is written
with one update. No change to public widget styling or its response contract.

## Migration sequence

1. Feedback intake: move submission validation and the write behind a port.
2. Inbox: status, notes, issue links, duplicate grouping, reply scheduling and
   the private report detail are extracted. Dashboard reads use a scoped reader;
   project list and detail now use a separate scoped reader and share inbox
   filtering and pagination where relevant.
3. Projects and widget configuration: creation, origin writes and appearance
   are extracted. Continue with the widget's public read/presence paths.
   Keep new product behavior separate.
4. Workspace and remaining capabilities: review membership, auth, presence and
   dashboard boundaries against what is already migrated. Leave route wiring,
   observability, database and queue mechanics in adapters.

Each change is independently reviewable. A slice is done when its entry points
delegate business decisions, its core is testable without framework boot, and the
PostgreSQL and HTTP behavior remain verified. Don't add a port around incidental
framework plumbing or move tenant policies into a generic shared module.
