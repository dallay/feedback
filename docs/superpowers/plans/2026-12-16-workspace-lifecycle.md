# Workspace Lifecycle Implementation Plan

> **For agentic workers:** Implement each independent slice using test-driven development. Do not use production for any validation.

**Goal:** Deliver complete workspace lifecycle rules for Margindrop without widening beta enrollment.

**Architecture:** Keep domain decisions independent of Laravel; adapters enforce those decisions atomically under a workspace lock. Vue/Inertia exposes only the actions users can take, but the backend is authoritative. Personal provisioning is a separate, additive release slice.

**Tech stack:** Laravel Rust, Vue/Inertia, PostgreSQL, SQLite tests, Playwright.

- [ ] Personal onboarding: in the verified first-account invitation transaction, provision one personal workspace and owner membership plus the invited team membership. Existing accounts keep their workspaces. Test concurrent redemption, rollback and navigation.
- [ ] Lifecycle domain and persistence: add archive date/recovery principal to workspaces, serialize membership changes, enforce at least one active owner, and use an explicit sole-owner confirmation for permanent deletion. Verify archive, restore, purge cutoff and foreign keys against PostgreSQL as well as SQLite.
- [ ] App management: use workspace-scoped GET settings and POST rename/remove/transfer/leave/delete, plus an authenticated recovery page. Test unauthorized attempts, settings, password confirmation and retry/fallback.
- [ ] Public and background lifecycle: stop new writes/delivery for archives, revoke pending invitations, cancel queued deliveries and check the archive in worker adapters. Existing in-flight network requests cannot be recalled.
- [ ] Documentation and rollout: record retention, backup behavior, access rules, tests and a migrate-before-release gate. No production changes during this PR.
