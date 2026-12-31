# Workspace membership, closure and retention

Workspace is the tenant boundary. A user is a global account; membership grants a
role in one active workspace. Projects, widget origins, feedback and delivery
configuration belong to that workspace, not to the account that created them.

## Member and owner actions

| Actor | Operation | Rule |
| --- | --- | --- |
| Member | Leave | The membership is removed; the workspace and its data remain. |
| Owner | Rename or invite | Requires a current owner membership. Renaming does not change the URL. Existing beta invitation rules still apply. |
| Owner | Remove a member | Only a non-owner member of the same workspace can be removed this way. The member's account and other memberships are unaffected. |
| Owner | Transfer ownership | An active member of the same workspace becomes owner before the initiating owner becomes a member. |
| Last owner with other members | Leave or permanently delete | Refused. Transfer ownership first. |
| Sole owner | Leave | The last membership is removed and the workspace is archived in the same transaction. |
| Sole owner | Permanently delete | The app asks for their current password, removes their last membership and deletes the now-empty workspace and its product data atomically. |

The beta remains invitation-only. New-account invitation enrollment
automatically provisions one private personal workspace alongside the invited
team membership (see [personal workspace onboarding](personal-workspace.md)
for the canonical specification); this does not enable public signup or change
which operator can manually create spaces. No global user-account deletion route
is introduced: workspace leave and deletion do not delete the user account.
Future account deletion must use these same ownership checks across all affected
spaces, rather than deleting user rows directly.

## Archive and recovery

- The former sole owner can restore the empty space from **Workspaces → Archived
  workspaces** before its deadline. Restoration recreates only their owner
  membership. A URL, former membership or invitation is not a recovery grant.
- Archived spaces leave the active selector, and their widget no longer accepts new
  feedback. Pending invitations are revoked and queued replies and webhook
  deliveries are cancelled; restoring a workspace does not automatically resume
  them. An external request already in flight cannot be recalled.
- An archive expires 30 days after its creation, measured using server time. At
  expiry it cannot be restored. The scheduler runs `workspaces:purge-expired`
  hourly, in batches of up to 100. It rechecks expiry and absence of memberships
  under the same workspace lock used by restore and invitation acceptance.
  A tenant label that conflicts with its project blocks deletion; investigate
  the conflicting records rather than overriding the protection.
- A permanent delete or expired archive removes primary database records. It
  does not erase backups instantly, or retract feedback or emails already sent
  to external systems. Backup expiry follows the deployment's backup retention;
  a restored backup must be reconciled with deletions before it serves traffic.

## Rollout and verification

1. Take a verified PostgreSQL backup and rehearse the additive migration
   `2026_12_16_141000_workspace_lifecycle` on a production-shaped disposable
   database. The migration does not archive or delete existing workspaces.
2. Apply that migration before starting web, worker or scheduler binaries that
   reference the new archive fields. Confirm migration status, not merely
   `/up`. For deployments using custom restricted roles, review workspace read
   and lock permissions; the test fixture grants are not production grants.
3. Validate owner/member permissions, restoration, and wrong-password rejection
   with synthetic accounts. Run the forced-purge test only on a disposable DB.
   Check the scheduler logs and keep the standard human-reviewed image promotion.
   Rolling the image back cannot undo an intentional permanent deletion.

For comparison, [Slack documents ownership transfer](https://slack.com/help/articles/204401633-Transfer-ownership-of-a-workspace-or-org)
and [owner-only, password-confirmed workspace deletion](https://slack.com/help/articles/204067366-Delete-a-workspace).
Margindrop additionally requires that no other members remain and uses a bounded,
recoverable archive for an ordinary departure.
