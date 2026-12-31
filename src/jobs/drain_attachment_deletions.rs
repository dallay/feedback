use laravel::queue::job;

use crate::feedback::infrastructure::laravel_feedback_attachments;

#[derive(laravel::queue::Queueable)]
pub struct DrainAttachmentDeletions {
    #[serde(default)]
    pub workspace_id: Option<u64>,
}

impl DrainAttachmentDeletions {
    pub(crate) const fn for_workspace(workspace_id: u64) -> Self {
        Self {
            workspace_id: Some(workspace_id),
        }
    }

    pub(crate) async fn dispatch_recoverably(self) {
        let workspace_id = self.workspace_id;
        if let Err(error) = self.dispatch().await {
            tracing::warn!(
                workspace_id,
                error = %error,
                "Attachment deletion drain job dispatch failed; hourly attachments:purge-expired will reconcile"
            );
        }
    }
}

#[job(retry_for = 30.minutes(), max_errors = 3, timeout = 5.minutes())]
impl DrainAttachmentDeletions {
    async fn handle(self) -> laravel::Result<()> {
        let _ = laravel_feedback_attachments::drain_due_outbox_deletions().await?;
        Ok(())
    }
}
