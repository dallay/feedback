use laravel::db::{self, Builder, FromRow, col, values};
use laravel::time::{Timestamp, ToSpan};

use super::application::{InvitationDelivery, InvitationStore, InvitationTokenSource};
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
        delivery: InvitationDelivery,
    ) -> laravel::Result<bool> {
        db::transaction(async move |_| {
            if !lock_owner(owner_id, workspace_id).await? {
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
                    mailbox_only: matches!(delivery, InvitationDelivery::MailboxOnly),
                    expires_at: expires_at,
                    created_at: now,
                    updated_at: now,
                })
                .await?;
            Ok(true)
        })
        .await
    }

    async fn revoke(&self, owner_id: u64, workspace_id: u64, invitation_id: u64) -> laravel::Result<bool> {
        db::transaction(async move |_| {
            if !lock_owner(owner_id, workspace_id).await? {
                return Ok(false);
            }
            let now = laravel::now().timestamp();
            let revoked = unused_invitations()
                .filter(col("id").eq(invitation_id))
                .filter(col("workspace_id").eq(workspace_id))
                .update(values! { revoked_at: now, updated_at: now })
                .await?;
            Ok(revoked == 1)
        })
        .await
    }

    async fn enroll(&self, token_digest: &str, name: &str, password: &str) -> laravel::Result<Option<u64>> {
        // Do not hash passwords for unknown, already consumed or expired tokens.
        let eligible = pending_invitation(token_digest)
            .filter(col("mailbox_only").eq(true))
            .filter(col("expires_at").gt(laravel::now().timestamp()))
            .exists()
            .await?;
        if !eligible {
            return Ok(None);
        }
        let password = laravel::hash::make(password).await?;
        db::transaction(async move |_| {
            let Some(invitation) = pending_invitation(token_digest)
                .filter(col("mailbox_only").eq(true))
                .lock_for_update()
                .first::<PendingInvitation>()
                .await?
            else {
                return Ok(None);
            };
            let now = laravel::now().timestamp();
            if invitation.expires_at <= now {
                return Ok(None);
            }

            // Do not change or verify an existing account, including historical case variants.
            let existing = db::default_connection()?
                .query("SELECT id FROM users WHERE lower(email) = $1 LIMIT 1")
                .bind(&invitation.email)
                .scalar::<u64>()
                .await?;
            if existing.is_some() {
                return Ok(None);
            }
            let inserted = db::table("users")
                .insert_or_ignore(values! {
                    name: name,
                    email: &invitation.email,
                    email_verified_at: now,
                    password: password.as_str(),
                    created_at: now,
                    updated_at: now,
                })
                .await?;
            if inserted != 1 {
                return Ok(None);
            }
            let user_id = db::table("users")
                .filter(col("email").eq(&invitation.email))
                .value::<u64>("id")
                .await?
                .ok_or_else(|| laravel::abort(500))?;
            if !consume(invitation.id, now).await? {
                return Err(laravel::abort(409));
            }
            add_member(invitation.workspace_id, user_id, now).await?;
            Ok(Some(invitation.workspace_id))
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

            let invitation = pending_invitation(token_digest)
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

            if !consume(invitation.id, now).await? {
                return Ok(None);
            }

            let existing = db::table("workspace_memberships")
                .filter(col("workspace_id").eq(invitation.workspace_id))
                .filter(col("user_id").eq(user_id))
                .exists()
                .await?;
            if !existing {
                add_member(invitation.workspace_id, user_id, now).await?;
            }
            Ok(Some(invitation.workspace_id))
        })
        .await
    }
}

async fn lock_owner(user_id: u64, workspace_id: u64) -> laravel::Result<bool> {
    Ok(db::table("workspace_memberships")
        .filter(col("workspace_id").eq(workspace_id))
        .filter(col("user_id").eq(user_id))
        .filter(col("role").eq("owner"))
        .lock_for_update()
        .value::<u64>("id")
        .await?
        .is_some())
}

fn unused_invitations() -> Builder {
    db::table("workspace_invitations")
        .filter(col("accepted_at").is_null())
        .filter(col("revoked_at").is_null())
}

fn pending_invitation(digest: &str) -> Builder {
    unused_invitations()
        .select([col("id"), col("workspace_id"), col("email"), col("expires_at")])
        .filter(col("token_digest").eq(digest))
}

async fn consume(id: u64, now: Timestamp) -> laravel::Result<bool> {
    Ok(unused_invitations()
        .filter(col("id").eq(id))
        .update(values! { accepted_at: now, updated_at: now })
        .await?
        == 1)
}

async fn add_member(workspace_id: u64, user_id: u64, now: Timestamp) -> laravel::Result<()> {
    db::table("workspace_memberships")
        .insert(values! {
            workspace_id: workspace_id,
            user_id: user_id,
            role: "member",
            created_at: now,
            updated_at: now,
        })
        .await?;
    Ok(())
}

/// Invalidate a possibly delivered token after a provider failure, without logging its value.
pub(crate) async fn cancel_delivery(workspace_id: u64, digest: &str) -> laravel::Result<()> {
    let now = laravel::now().timestamp();
    unused_invitations()
        .filter(col("workspace_id").eq(workspace_id))
        .filter(col("token_digest").eq(digest))
        .filter(col("mailbox_only").eq(true))
        .update(values! { revoked_at: now, updated_at: now })
        .await?;
    Ok(())
}
