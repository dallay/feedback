use laravel::db::{self, FromRow, col};
use laravel::time::Timestamp;

use super::attachment_storage;
use super::postgres_workspace;
use crate::feedback::application::feedback_attachment::{
    FeedbackAttachmentDeleter, FeedbackAttachmentReader, PrivateAttachment,
};
use crate::models::{Feedback, FeedbackAttachment, Project};

const PURGE_BATCH: u64 = 100;
const SECONDS_PER_DAY: i64 = 86_400;

pub(crate) struct LaravelFeedbackAttachment {
    pub(crate) workspace_id: u64,
    pub(crate) project_id: u64,
}

#[derive(FromRow)]
struct ExpiredAttachmentRow {
    id: u64,
    disk: String,
    storage_key: String,
}

impl FeedbackAttachmentReader for LaravelFeedbackAttachment {
    type Error = laravel::Error;

    async fn read(&self, feedback_id: u64) -> laravel::Result<PrivateAttachment> {
        let attachment = postgres_workspace::transaction(self.workspace_id, async move || {
            let _project = Project::first_where(
                Project::id.eq(self.project_id) & Project::workspace_id.eq(Some(self.workspace_id)),
            )
            .await?
            .ok_or_else(|| laravel::abort(404))?;
            let feedback =
                Feedback::first_where(Feedback::id.eq(feedback_id) & Feedback::project_id.eq(self.project_id))
                    .await?
                    .ok_or_else(|| laravel::abort(404))?;
            FeedbackAttachment::first_where(FeedbackAttachment::feedback_id.eq(feedback.id))
                .await?
                .ok_or_else(|| laravel::abort(404))
        })
        .await?;

        let bytes = attachment_storage::read_object(&attachment.disk, &attachment.storage_key).await?;
        Ok(PrivateAttachment {
            content_type: attachment.content_type,
            bytes,
        })
    }
}

impl FeedbackAttachmentDeleter for LaravelFeedbackAttachment {
    type Error = laravel::Error;

    async fn delete(&self, feedback_id: u64) -> laravel::Result<()> {
        let target = postgres_workspace::transaction(self.workspace_id, async move || {
            let _project = Project::first_where(
                Project::id.eq(self.project_id) & Project::workspace_id.eq(Some(self.workspace_id)),
            )
            .await?
            .ok_or_else(|| laravel::abort(404))?;
            let feedback =
                Feedback::first_where(Feedback::id.eq(feedback_id) & Feedback::project_id.eq(self.project_id))
                    .await?
                    .ok_or_else(|| laravel::abort(404))?;
            let Some(attachment) =
                FeedbackAttachment::first_where(FeedbackAttachment::feedback_id.eq(feedback.id)).await?
            else {
                return Ok(None);
            };
            Ok(Some((attachment.id, attachment.disk, attachment.storage_key)))
        })
        .await?;

        let Some((attachment_id, disk, storage_key)) = target else {
            return Ok(());
        };

        attachment_storage::delete_object(&disk, &storage_key).await?;

        postgres_workspace::transaction(self.workspace_id, async move || {
            db::table("feedback_attachments")
                .filter(col("id").eq(attachment_id))
                .delete()
                .await?;
            Ok(())
        })
        .await
    }
}

pub(crate) async fn purge_expired_attachments() -> laravel::Result<u64> {
    let retention_days = i64::try_from(attachment_storage::retention_days()).unwrap_or(90);
    let retention_seconds = retention_days.saturating_mul(SECONDS_PER_DAY);
    let cutoff_epoch = laravel::now().timestamp().as_second().saturating_sub(retention_seconds);
    let cutoff = Timestamp::from_second(cutoff_epoch).map_err(|_| laravel::abort(500))?;

    let mut total_purged = 0u64;
    let mut after_id = 0u64;
    loop {
        let expired = db::table("feedback_attachments")
            .select(["id", "disk", "storage_key"])
            .filter(col("created_at").le(cutoff))
            .filter(col("id").gt(after_id))
            .order_by(col("id").asc())
            .limit(PURGE_BATCH)
            .get::<ExpiredAttachmentRow>()
            .await?;

        if expired.is_empty() {
            break;
        }

        let batch_len = u64::try_from(expired.len()).unwrap_or(0);
        for row in expired {
            after_id = row.id;
            if let Err(error) = attachment_storage::delete_object(&row.disk, &row.storage_key).await {
                tracing::warn!(
                    attachment_id = row.id,
                    disk = %row.disk,
                    storage_key = %row.storage_key,
                    %error,
                    "failed to delete expired feedback attachment object; keeping metadata row for retry"
                );
                continue;
            }
            db::table("feedback_attachments")
                .filter(col("id").eq(row.id))
                .delete()
                .await?;
            total_purged += 1;
        }

        if batch_len < PURGE_BATCH {
            break;
        }
    }

    Ok(total_purged)
}
