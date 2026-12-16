use laravel::db::{self, Builder, FromRow, col, values};
use laravel::time::{Dates, Timestamp, ToSpan};

use super::application::{InvitationDelivery, InvitationStore, InvitationTokenSource};
use super::domain::{DeliveryState, InvitationToken, InviteAddress};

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
            if !lock_invitation_workspace(token_digest).await? {
                return Ok(None);
            }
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
            crate::services::workspaces::provision_personal(user_id, now).await?;
            add_member(invitation.workspace_id, user_id, now).await?;
            Ok(Some(invitation.workspace_id))
        })
        .await
    }

    async fn accept(&self, user_id: u64, token_digest: &str) -> laravel::Result<Option<u64>> {
        db::transaction(async move |_| {
            if !lock_invitation_workspace(token_digest).await? {
                return Ok(None);
            }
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

async fn lock_invitation_workspace(token_digest: &str) -> laravel::Result<bool> {
    let Some(id) = pending_invitation(token_digest).value::<u64>("workspace_id").await? else {
        return Ok(false);
    };
    crate::services::workspace_activity::lock_active(id).await
}

async fn lock_owner(user_id: u64, workspace_id: u64) -> laravel::Result<bool> {
    if !crate::services::workspace_activity::lock_active(workspace_id).await?
        || db::table("personal_workspaces")
            .filter(col("workspace_id").eq(workspace_id))
            .exists()
            .await?
    {
        return Ok(false);
    }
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

#[derive(FromRow)]
struct DeliveryRow {
    id: u64,
    email: String,
    expires_at: Timestamp,
    updated_at: Timestamp,
    delivery_state: Option<String>,
}

pub(crate) enum QueueRequest {
    Enqueue(u64),
    AlreadyRequested,
}

pub(crate) enum MailboxClaim {
    Ready(InviteAddress, InvitationToken),
    Busy,
    Complete,
}

pub(crate) async fn request_delivery(
    owner_id: u64,
    workspace_id: u64,
    email: &InviteAddress,
    beta_requested_at: Option<i64>,
) -> laravel::Result<Option<QueueRequest>> {
    db::transaction(async move |_| {
        if !lock_owner(owner_id, workspace_id).await? {
            return Ok(None);
        }
        // Serialize issuers in this workspace, not just repeated clicks by one owner.
        if db::table("workspaces")
            .filter(col("id").eq(workspace_id))
            .lock_for_update()
            .value::<u64>("id")
            .await?
            .is_none()
        {
            return Ok(None);
        }
        let now = laravel::now().timestamp();
        let same_target = || {
            db::table("workspace_invitations")
                .filter(col("workspace_id").eq(workspace_id))
                .filter(col("email").eq(email.as_str()))
                .filter(col("mailbox_only").eq(true))
        };
        if let Some(requested_at) = beta_requested_at
            && let Some(row) = same_target()
                .filter(col("beta_requested_at").eq(requested_at))
                .first::<DeliveryRow>()
                .await?
        {
            // Recover the same invitation even if it has already been accepted.
            return Ok(Some(queue_request(row)));
        }
        let mut active = same_target()
            .filter(col("accepted_at").is_null())
            .filter(col("revoked_at").is_null())
            .filter(col("expires_at").gt(now));
        if beta_requested_at.is_some() {
            active = active.filter(col("beta_requested_at").is_null());
        }
        if let Some(row) = active.first::<DeliveryRow>().await? {
            if let Some(requested_at) = beta_requested_at {
                db::table("workspace_invitations")
                    .filter(col("id").eq(row.id))
                    .update(values! { beta_requested_at: requested_at })
                    .await?;
            }
            return Ok(Some(queue_request(row)));
        }
        let expires_at = now.checked_add(24.hours()).map_err(|_| laravel::abort(500))?;
        // Reserve the non-null digest column without creating a redeemable token.
        // An actual SHA-256 digest can never begin with "queued:".
        let placeholder = format!("queued:{}", laravel::str::uuid());
        let id = db::table("workspace_invitations")
            .insert_get_id(
                values! {
                    workspace_id: workspace_id,
                    invited_by: owner_id,
                    email: email.as_str(),
                    token_digest: placeholder,
                    mailbox_only: true,
                    delivery_state: DeliveryState::Queued.as_str(),
                    beta_requested_at: beta_requested_at,
                    expires_at: expires_at,
                    created_at: now,
                    updated_at: now,
                },
                "id",
            )
            .await?;
        Ok(Some(QueueRequest::Enqueue(
            u64::try_from(id).map_err(|_| laravel::abort(500))?,
        )))
    })
    .await
}

fn queue_request(row: DeliveryRow) -> QueueRequest {
    if row.delivery_state.as_deref() == Some(DeliveryState::Queued.as_str()) {
        // A request interrupted before queue dispatch can be safely recovered.
        QueueRequest::Enqueue(row.id)
    } else {
        QueueRequest::AlreadyRequested
    }
}

pub(crate) async fn claim_mailbox(invitation_id: u64) -> laravel::Result<MailboxClaim> {
    db::transaction(async move |_| {
        let Some(row) = unused_invitations()
            .filter(col("id").eq(invitation_id))
            .filter(col("mailbox_only").eq(true))
            .lock_for_update()
            .first::<DeliveryRow>()
            .await?
        else {
            return Ok(MailboxClaim::Complete);
        };
        let now = laravel::now();
        match row.delivery_state.as_deref() {
            Some(state) if state == DeliveryState::Queued.as_str() && row.expires_at > now.timestamp() => {
                let Some(address) = InviteAddress::parse(&row.email) else {
                    return Err(laravel::abort(500));
                };
                let token = OsInvitationTokens.new_token()?;
                let expires_at = now
                    .timestamp()
                    .checked_add(24.hours())
                    .map_err(|_| laravel::abort(500))?;
                let claimed = unused_invitations()
                    .filter(col("id").eq(invitation_id))
                    .filter(col("delivery_state").eq(DeliveryState::Queued.as_str()))
                    .update(values! {
                        delivery_state: DeliveryState::Sending.as_str(),
                        token_digest: token.digest(),
                        expires_at: expires_at,
                        updated_at: now.timestamp(),
                    })
                    .await?;
                Ok(if claimed == 1 {
                    MailboxClaim::Ready(address, token)
                } else {
                    MailboxClaim::Complete
                })
            }
            Some(state) if state == DeliveryState::Sending.as_str() => {
                if row.updated_at > now.minus(2.minutes()).timestamp() {
                    return Ok(MailboxClaim::Busy);
                }
                finish_delivery(invitation_id, DeliveryState::Unconfirmed).await?;
                Ok(MailboxClaim::Complete)
            }
            _ => Ok(MailboxClaim::Complete),
        }
    })
    .await
}

pub(crate) async fn disable_queued_delivery(id: u64) -> laravel::Result<()> {
    let now = laravel::now().timestamp();
    unused_invitations()
        .filter(col("id").eq(id))
        .filter(col("delivery_state").eq(DeliveryState::Queued.as_str()))
        .update(values! {
            delivery_state: DeliveryState::Failed.as_str(),
            revoked_at: now,
            updated_at: now,
        })
        .await?;
    Ok(())
}

pub(crate) async fn can_deliver(id: u64) -> laravel::Result<bool> {
    unused_invitations()
        .filter(col("id").eq(id))
        .filter(col("delivery_state").eq(DeliveryState::Sending.as_str()))
        .exists()
        .await
}

pub(crate) async fn finish_delivery(id: u64, state: DeliveryState) -> laravel::Result<()> {
    db::transaction(async move |_| {
        let now = laravel::now().timestamp();
        let finished = db::table("workspace_invitations")
            .filter(col("id").eq(id))
            .filter(col("delivery_state").eq(DeliveryState::Sending.as_str()))
            .update(values! { delivery_state: state.as_str(), updated_at: now })
            .await?;
        if finished == 1 && matches!(state, DeliveryState::Failed | DeliveryState::Unconfirmed) {
            // Never undo a redemption that completed while provider I/O was in flight.
            unused_invitations()
                .filter(col("id").eq(id))
                .update(values! { revoked_at: now })
                .await?;
        }
        Ok(())
    })
    .await
}
