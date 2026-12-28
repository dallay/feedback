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
        let removed = postgres_workspace::transaction(self.workspace_id, async move || {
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
            db::table("feedback_attachments")
                .filter(col("id").eq(attachment.id))
                .delete()
                .await?;
            Ok(Some((attachment.disk, attachment.storage_key)))
        })
        .await?;

        if let Some((disk, storage_key)) = removed {
            attachment_storage::delete_object(&disk, &storage_key).await?;
        }
        Ok(())
    }
}

pub(crate) async fn purge_expired_attachments() -> laravel::Result<u64> {
    let retention_days = i64::try_from(attachment_storage::retention_days()).unwrap_or(90);
    let retention_seconds = retention_days.saturating_mul(SECONDS_PER_DAY);
    let cutoff_epoch = laravel::now().timestamp().as_second().saturating_sub(retention_seconds);
    let cutoff = Timestamp::from_second(cutoff_epoch).map_err(|_| laravel::abort(500))?;

    let mut total_purged = 0u64;
    loop {
        let batch = db::transaction(async move |_| {
            let expired = db::table("feedback_attachments")
                .select(["id", "disk", "storage_key"])
                .filter(col("created_at").le(cutoff))
                .order_by(col("created_at").asc())
                .order_by(col("id").asc())
                .limit(PURGE_BATCH)
                .get::<ExpiredAttachmentRow>()
                .await?;

            if expired.is_empty() {
                return Ok(Vec::new());
            }

            let mut objects = Vec::with_capacity(expired.len());
            for row in expired {
                db::table("feedback_attachments")
                    .filter(col("id").eq(row.id))
                    .delete()
                    .await?;
                objects.push((row.disk, row.storage_key));
            }
            Ok(objects)
        })
        .await?;

        if batch.is_empty() {
            break;
        }

        let batch_len = u64::try_from(batch.len()).unwrap_or(0);
        attachment_storage::delete_objects_best_effort(&batch).await;
        total_purged += batch_len;

        if batch_len < PURGE_BATCH {
            break;
        }
    }

    Ok(total_purged)
}
