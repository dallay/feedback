use laravel::queue::{Attempt, job};
use laravel::time::ToSpan;

use crate::config::invitations;
use crate::services::workspace_activity;
use crate::workspace_invitations::{
    domain::DeliveryState,
    laravel_adapter::{self, MailboxClaim},
    mailbox,
};

/// Persist only the durable invitation ID in the queue envelope.
#[derive(laravel::queue::Queueable)]
pub struct SendWorkspaceInvitation {
    pub invitation_id: u64,
}

#[job(retry_for = 20.minutes(), max_errors = 3, timeout = 30.seconds())]
impl SendWorkspaceInvitation {
    async fn handle(self, attempt: &Attempt) -> laravel::Result<()> {
        let id = self.invitation_id;
        if !workspace_activity::invitation_workspace_is_active(id).await? {
            return Ok(());
        }
        if !invitations::enabled() {
            laravel_adapter::disable_queued_delivery(id).await?;
            return laravel_adapter::finish_delivery(id, DeliveryState::Unconfirmed).await;
        }
        let (address, token) = match laravel_adapter::claim_mailbox(id).await? {
            MailboxClaim::Ready(address, token) => (address, token),
            MailboxClaim::Busy => {
                attempt.release(30.seconds());
                return Ok(());
            }
            MailboxClaim::Complete => return Ok(()),
        };
        let Some(link) = mailbox::invitation_url(&laravel::config().app.url, &token) else {
            return laravel_adapter::finish_delivery(id, DeliveryState::Failed).await;
        };
        if !laravel_adapter::can_deliver(id).await? || !workspace_activity::invitation_workspace_is_active(id).await? {
            return Ok(());
        }
        // Never hold a transaction during provider I/O. A retry reconciles the claim, not the send.
        let state = if mailbox::deliver(&address, link).await {
            DeliveryState::Sent
        } else {
            DeliveryState::Unconfirmed
        };
        laravel_adapter::finish_delivery(id, state).await
    }
}
