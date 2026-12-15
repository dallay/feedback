# Private beta waitlist operations

Keep the existing D1 inbox and public intake; the independent embedded form writes to that same inbox. No public registration, automatic invitation, or production switch is part of this PR.

1. Add a dedicated server-to-server Pages function with a separate capability, fixed queries and bounded results. Store operator decisions separately from submitted addresses so existing D1 entries remain pending by default. Apply the additive schema before activation.
2. Expose one authenticated Margindrop page to the existing configured beta operator. Invite only into a server-verified owned workspace. Reserve the decision in D1 before enqueueing through the existing invitation service; a retry must use the same workspace and recover a partial failure. Report queued, not delivered.
3. Ship a responsive dashboard with counts, search, a table, and explicit confirmation. No contact data in URLs, diagnostics, caches, demo fixtures or evidence. Verify unauthorised routes, translated UI, action retries and workspace isolation. Add deployment steps for a narrow outbound HTTPS path; never enable an unrestricted public API or publish real requests during testing.
