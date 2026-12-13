use laravel::db::{self, FromRow, col, values};
use laravel::time::{Timestamp, ToSpan};

use super::application::{InvitationStore, InvitationTokenSource};
use super::domain::{InvitationToken, InviteAddress};

pub struct OsInvitationTokens;

impl InvitationTokenSource for OsInvitationTokens {
    type Error = laravel::Error;

    fn new_token(&self) -> laravel::Result<InvitationToken> {
        let mut bytes = [0; InvitationToken::LENGTH / 2];
        getrandom::fill(&mut bytes).map_err(|_| laravel::abort(500))?;
        InvitationToken::parse(hex::encode(bytes)).ok_or_else(|| laravel::abort(500))
    }
}

pub struct LaravelInvitationStore;

#[derive(FromRow)]
struct VerifiedAccount {
    email: String,
}

#[derive(FromRow)]
struct PendingInvitation {
    id: u64,
    workspace_id: u64,
    email: String,
    expires_at: Timestamp,
}

impl InvitationStore for LaravelInvitationStore {
    type Error = laravel::Error;

    async fn issue(
        &self,
        owner_id: u64,
        workspace_id: u64,
        email: &InviteAddress,
        token_digest: &str,
    ) -> laravel::Result<bool> {
        db::transaction(async move |_| {
            let owner = db::table("workspace_memberships")
                .filter(col("workspace_id").eq(workspace_id))
                .filter(col("user_id").eq(owner_id))
                .filter(col("role").eq("owner"))
                .lock_for_update()
                .value::<u64>("id")
                .await?;
            if owner.is_none() {
                return Ok(false);
            }
            let now = laravel::now().timestamp();
            let expires_at = now.checked_add(24.hours()).map_err(|_| laravel::abort(500))?;
            db::table("workspace_invitations")
                .insert(values! {
                    workspace_id: workspace_id,
                    invited_by: owner_id,
                    email: email.as_str(),
                    token_digest: token_digest,
                    expires_at: expires_at,
                    created_at: now,
                    updated_at: now,
                })
                .await?;
            Ok(true)
        })
        .await
    }

    async fn accept(&self, user_id: u64, token_digest: &str) -> laravel::Result<Option<u64>> {
        db::transaction(async move |_| {
            // Serialize multiple invitations accepted by the same identity and lock verification state.
            let user = db::table("users")
                .select([col("email")])
                .filter(col("id").eq(user_id))
                .filter(col("email_verified_at").is_not_null())
                .lock_for_update()
                .first::<VerifiedAccount>()
                .await?;
            let Some(user_email) = user.and_then(|user| InviteAddress::parse(&user.email)) else {
                return Ok(None);
            };

            let invitation = db::table("workspace_invitations")
                .select([col("id"), col("workspace_id"), col("email"), col("expires_at")])
                .filter(col("token_digest").eq(token_digest))
                .filter(col("accepted_at").is_null())
                .lock_for_update()
                .first::<PendingInvitation>()
                .await?;
            let Some(invitation) = invitation else {
                return Ok(None);
            };

            let now = laravel::now().timestamp();
            if invitation.email != user_email.as_str() || invitation.expires_at <= now {
                return Ok(None);
            }

            let consumed = db::table("workspace_invitations")
                .filter(col("id").eq(invitation.id))
                .filter(col("accepted_at").is_null())
                .update(values! { accepted_at: now, updated_at: now })
                .await?;
            if consumed != 1 {
                return Ok(None);
            }

            let existing = db::table("workspace_memberships")
                .filter(col("workspace_id").eq(invitation.workspace_id))
                .filter(col("user_id").eq(user_id))
                .exists()
                .await?;
            if !existing {
                db::table("workspace_memberships")
                    .insert(values! {
                        workspace_id: invitation.workspace_id,
                        user_id: user_id,
                        role: "member",
                        created_at: now,
                        updated_at: now,
                    })
                    .await?;
            }
            Ok(Some(invitation.workspace_id))
        })
        .await
    }
}
