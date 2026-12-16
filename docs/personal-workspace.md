# Personal workspace onboarding

Margindrop remains invitation-only. When a verified mailbox invitation creates
a new account, the invitation transaction consumes the token, creates one
private personal workspace with an owner membership, and adds a member
membership to the inviting team. A failure rolls back the entire operation.

The personal association has one unique account and one unique workspace. Its
slug is random and does not expose a name or email. Personal workspaces cannot issue team invitations. The inviting team is
remembered for the first sign-in and the user may switch to the personal space.
The dashboard checks membership before using a remembered selection.

Redeeming invitations as an existing account neither provisions another
personal space nor changes an existing role. Existing accounts and the
historical legacy workspace are not backfilled. The private beta restriction on
manually creating additional workspaces is unchanged.

Apply the additive migration before deploying a binary with this onboarding
flow. No existing workspace, membership, project, or public widget changes.
