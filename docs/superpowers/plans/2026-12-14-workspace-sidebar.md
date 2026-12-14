# Workspace Sidebar Implementation Plan

> For agentic workers: Use superpowers:executing-plans.

1. Exercise sidebar serialization for an authorized space, a different
   membership, and a user with no access. Exercise remembered workspace
   validation without changing explicit per-tab URLs or unqualified writes.
2. Share only the active workspace, membership labels and account display
   fields. Reuse the current shadcn-vue dropdown primitives.
3. Exercise keyboard and mobile switching and the account menu in Playwright.
   Capture before and after against disposable test data.
4. Separately add a server-enforced beta provisioner, disabled by default.
   Use an explicitly configured verified account, write the workspace and
   owner membership atomically, and leave general registration disabled.
