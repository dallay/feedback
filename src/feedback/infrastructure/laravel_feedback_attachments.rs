use laravel::db::{self, FromRow, col};
use tracing::warn;

use crate::feedback::application::attachments::{AttachmentBinary, AttachmentRetentionStore, FeedbackAttachmentStore};
use crate::models::Project;

use super::{attachment_storage, postgres_workspace};

const PURGE_BATCH: u64 = 100;

pub(crate) struct LaravelFeedbackAttachments {
    pub(crate) workspace_id: u64,
    pub(crate) project_id: u64,
}

pub(crate) struct LaravelAttachmentRetention;

#[derive(FromRow)]
struct AttachmentRecord {
    id: u64,
    disk: String,
    storage_path: String,
    mime_type: String,
}

#[derive(FromRow)]
struct AttachmentStorageRef {
    disk: String,
    storage_path: String,
}

impl FeedbackAttachmentStore for LaravelFeedbackAttachments {
    type Error = laravel::Error;

    async fn read_binary(&self, feedback_id: u64) -> laravel::Result<Option<AttachmentBinary>> {
        let workspace_id = self.workspace_id;
        let project_id = self.project_id;

        let record = postgres_workspace::transaction(workspace_id, async move || {
            let project_exists = Project::query()
                .filter(Project::id.eq(project_id) & Project::workspace_id.eq(Some(workspace_id)))
                .exists()
                .await?;
            if !project_exists {
                return Ok(None);
            }

            db::table("feedback_attachments")
                .select(["id", "disk", "storage_path", "mime_type"])
                .filter(
                    col("feedback_id").eq(feedback_id)
                        & col("project_id").eq(project_id)
                        & col("workspace_id").eq(workspace_id),
                )
                .first::<AttachmentRecord>()
                .await
        })
        .await?;

        let Some(record) = record else {
            return Ok(None);
        };

        let Some(bytes) = attachment_storage::get_bytes(&record.disk, &record.storage_path).await? else {
            return Ok(None);
        };

        Ok(Some(AttachmentBinary {
            mime_type: record.mime_type,
            bytes,
        }))
    }

    async fn delete_attachment(&self, feedback_id: u64) -> laravel::Result<bool> {
        let workspace_id = self.workspace_id;
        let project_id = self.project_id;

        let removed = postgres_workspace::transaction(workspace_id, async move || {
            let project_exists = Project::query()
                .filter(Project::id.eq(project_id) & Project::workspace_id.eq(Some(workspace_id)))
                .exists()
                .await?;
            if !project_exists {
                return Err(laravel::abort(404));
            }

            let feedback_exists = db::table("feedbacks")
                .filter(col("id").eq(feedback_id) & col("project_id").eq(project_id))
                .exists()
                .await?;
            if !feedback_exists {
                return Err(laravel::abort(404));
            }

            let record = db::table("feedback_attachments")
                .select(["id", "disk", "storage_path", "mime_type"])
                .filter(
                    col("feedback_id").eq(feedback_id)
                        & col("project_id").eq(project_id)
                        & col("workspace_id").eq(workspace_id),
                )
                .first::<AttachmentRecord>()
                .await?;

            let Some(record) = record else {
                return Ok(None);
            };

            db::table("feedback_attachments")
                .filter(col("id").eq(record.id) & col("workspace_id").eq(workspace_id))
                .delete()
                .await?;

            Ok(Some((record.disk, record.storage_path)))
        })
        .await?;

        if let Some((disk, path)) = removed {
            attachment_storage::delete_best_effort(&[(disk, path)]).await;
            Ok(true)
        } else {
            Ok(false)
        }
    }
}

impl AttachmentRetentionStore for LaravelAttachmentRetention {
    type Error = laravel::Error;

    async fn purge_expired(&self) -> laravel::Result<u64> {
        let now = laravel::now().timestamp();
        let mut purged: u64 = 0;

        loop {
            let batch = db::table("feedback_attachments")
                .select(["id", "disk", "storage_path", "mime_type"])
                .filter(col("expires_at").le(now))
                .order_by(col("expires_at").asc())
                .order_by(col("id").asc())
                .limit(PURGE_BATCH)
                .get::<AttachmentRecord>()
                .await?;

            if batch.is_empty() {
                break;
            }

            let mut deleted_in_batch = 0u64;
            for record in batch {
                if let Err(error) = attachment_storage::delete_object(&record.disk, &record.storage_path).await {
                    warn!(
                        attachment_id = record.id,
                        disk = %record.disk,
                        path = %record.storage_path,
                        error = %error,
                        "failed to purge expired attachment file from storage; leaving metadata for retry"
                    );
                    continue;
                }

                let rows = db::table("feedback_attachments")
                    .filter(col("id").eq(record.id))
                    .delete()
                    .await?;
                if rows > 0 {
                    deleted_in_batch += 1;
                }
            }

            purged += deleted_in_batch;
            if deleted_in_batch == 0 {
                break;
            }
        }

        Ok(purged)
    }
}

pub(crate) async fn collect_workspace_objects(workspace_id: u64) -> laravel::Result<Vec<(String, String)>> {
    let rows = db::table("feedback_attachments")
        .select(["disk", "storage_path"])
        .filter(col("workspace_id").eq(workspace_id))
        .get::<AttachmentStorageRef>()
        .await?;
    Ok(rows.into_iter().map(|row| (row.disk, row.storage_path)).collect())
}

pub(crate) async fn delete_workspace_objects(objects: &[(String, String)]) {
    attachment_storage::delete_best_effort(objects).await;
}
