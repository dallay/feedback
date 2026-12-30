use laravel::db::{self, FromRow, col, values};
use laravel::time::{Timestamp, ToSpan};
use tracing::warn;

use crate::feedback::application::attachments::{AttachmentBinary, AttachmentRetentionStore, FeedbackAttachmentStore};
use crate::models::Project;

use super::{attachment_storage, postgres_workspace};

const PURGE_BATCH: u64 = 100;
const MAX_BACKOFF_MINUTES: i64 = 60;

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

#[derive(FromRow)]
struct PendingDeletionRecord {
    id: u64,
    disk: String,
    storage_path: String,
    attempts: i32,
}

fn next_backoff_timestamp(now: Timestamp, attempts: i32) -> Timestamp {
    let shift = u32::try_from(attempts.clamp(0, 6)).unwrap_or(6);
    let minutes = (1i64 << shift).min(MAX_BACKOFF_MINUTES);
    now.checked_add((minutes * 60).seconds()).unwrap_or(now)
}

pub(crate) async fn enqueue_deletion_intent(
    disk: &str,
    storage_path: &str,
    next_attempt_at: Timestamp,
) -> laravel::Result<()> {
    let exists = db::table("attachment_deletions")
        .filter(col("storage_path").eq(storage_path))
        .exists()
        .await?;
    if exists {
        return Ok(());
    }
    let now = laravel::now().timestamp();
    db::table("attachment_deletions")
        .insert(values! {
            disk: disk,
            storage_path: storage_path,
            attempts: 0i32,
            next_attempt_at: next_attempt_at,
            created_at: now,
            updated_at: now,
        })
        .await?;
    Ok(())
}

pub(crate) async fn clear_deletion_intent(storage_path: &str) -> laravel::Result<()> {
    db::table("attachment_deletions")
        .filter(col("storage_path").eq(storage_path))
        .delete()
        .await?;
    Ok(())
}

async fn mark_deletion_retry(storage_path: &str) -> laravel::Result<()> {
    let now = laravel::now().timestamp();
    let existing = db::table("attachment_deletions")
        .select(["id", "disk", "storage_path", "attempts"])
        .filter(col("storage_path").eq(storage_path))
        .first::<PendingDeletionRecord>()
        .await?;
    if let Some(row) = existing {
        let next_attempts = row.attempts.saturating_add(1);
        let next_attempt_at = next_backoff_timestamp(now, next_attempts);
        db::table("attachment_deletions")
            .filter(col("id").eq(row.id))
            .update(values! {
                attempts: next_attempts,
                next_attempt_at: next_attempt_at,
                updated_at: now,
            })
            .await?;
    }
    Ok(())
}

pub(crate) async fn reconcile_deletion_now(disk: &str, storage_path: &str) -> laravel::Result<()> {
    match attachment_storage::delete_object(disk, storage_path).await {
        Ok(()) => {
            db::table("feedback_attachments")
                .filter(col("storage_path").eq(storage_path) & col("deleted_at").is_not_null())
                .delete()
                .await?;
            clear_deletion_intent(storage_path).await?;
            Ok(())
        }
        Err(error) => {
            if let Err(retry_error) = mark_deletion_retry(storage_path).await {
                warn!(
                    disk = %disk,
                    path = %storage_path,
                    error = %retry_error,
                    "failed to bump retry backoff for pending attachment deletion"
                );
            }
            Err(error)
        }
    }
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
                        & col("workspace_id").eq(workspace_id)
                        & col("deleted_at").is_null(),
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

        let target = postgres_workspace::transaction(workspace_id, async move || {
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
                        & col("workspace_id").eq(workspace_id)
                        & col("deleted_at").is_null(),
                )
                .first::<AttachmentRecord>()
                .await?;

            let Some(record) = record else {
                return Ok(None);
            };

            let now = laravel::now().timestamp();
            db::table("feedback_attachments")
                .filter(col("id").eq(record.id) & col("workspace_id").eq(workspace_id))
                .update(values! { deleted_at: now, updated_at: now })
                .await?;
            enqueue_deletion_intent(&record.disk, &record.storage_path, now).await?;

            Ok(Some((record.id, record.disk, record.storage_path)))
        })
        .await?;

        let Some((record_id, disk, path)) = target else {
            return Ok(false);
        };

        if let Err(error) = attachment_storage::delete_object(&disk, &path).await {
            warn!(
                attachment_id = record_id,
                disk = %disk,
                path = %path,
                error = %error,
                "failed to delete owner screenshot from storage; retaining tombstone and outbox entry for retry"
            );
            let _ = mark_deletion_retry(&path).await;
            return Err(laravel::abort(503));
        }

        postgres_workspace::transaction(workspace_id, async move || {
            db::table("feedback_attachments")
                .filter(col("id").eq(record_id) & col("workspace_id").eq(workspace_id))
                .delete()
                .await?;
            clear_deletion_intent(&path).await?;
            Ok(())
        })
        .await?;

        Ok(true)
    }
}

async fn drain_due_outbox_deletions(now: Timestamp) -> laravel::Result<u64> {
    let mut purged = 0u64;
    loop {
        let batch = db::table("attachment_deletions")
            .select(["id", "disk", "storage_path", "attempts"])
            .filter(col("next_attempt_at").le(now))
            .order_by(col("next_attempt_at").asc())
            .order_by(col("id").asc())
            .limit(PURGE_BATCH)
            .get::<PendingDeletionRecord>()
            .await?;

        if batch.is_empty() {
            break;
        }

        let mut progressed = 0u64;
        for row in batch {
            match attachment_storage::delete_object(&row.disk, &row.storage_path).await {
                Ok(()) => {
                    db::table("feedback_attachments")
                        .filter(col("storage_path").eq(row.storage_path.as_str()) & col("deleted_at").is_not_null())
                        .delete()
                        .await?;
                    db::table("attachment_deletions")
                        .filter(col("id").eq(row.id))
                        .delete()
                        .await?;
                    progressed += 1;
                }
                Err(error) => {
                    warn!(
                        deletion_id = row.id,
                        disk = %row.disk,
                        path = %row.storage_path,
                        error = %error,
                        "failed to reconcile pending attachment deletion; backing off for retry"
                    );
                    let next_attempts = row.attempts.saturating_add(1);
                    let next_attempt_at = next_backoff_timestamp(now, next_attempts);
                    db::table("attachment_deletions")
                        .filter(col("id").eq(row.id))
                        .update(values! {
                            attempts: next_attempts,
                            next_attempt_at: next_attempt_at,
                            updated_at: now,
                        })
                        .await?;
                }
            }
        }

        purged += progressed;
        if progressed == 0 {
            break;
        }
    }
    Ok(purged)
}

async fn purge_expired_active_attachments(now: Timestamp) -> laravel::Result<u64> {
    let mut purged = 0u64;
    loop {
        let batch = db::table("feedback_attachments")
            .select(["id", "disk", "storage_path", "mime_type"])
            .filter(col("expires_at").le(now) & col("deleted_at").is_null())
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

impl AttachmentRetentionStore for LaravelAttachmentRetention {
    type Error = laravel::Error;

    async fn purge_expired(&self) -> laravel::Result<u64> {
        let now = laravel::now().timestamp();
        let reconciled = drain_due_outbox_deletions(now).await?;
        let expired = purge_expired_active_attachments(now).await?;
        Ok(reconciled + expired)
    }
}

pub(crate) async fn enqueue_workspace_objects_in_tx(workspace_id: u64) -> laravel::Result<Vec<(String, String)>> {
    let rows = db::table("feedback_attachments")
        .select(["disk", "storage_path"])
        .filter(col("workspace_id").eq(workspace_id))
        .get::<AttachmentStorageRef>()
        .await?;

    let now = laravel::now().timestamp();
    let mut objects = Vec::with_capacity(rows.len());
    for row in rows {
        enqueue_deletion_intent(&row.disk, &row.storage_path, now).await?;
        objects.push((row.disk, row.storage_path));
    }
    Ok(objects)
}

pub(crate) async fn drain_workspace_deletions(objects: &[(String, String)]) {
    for (disk, path) in objects {
        if let Err(error) = reconcile_deletion_now(disk, path).await {
            warn!(
                disk = %disk,
                path = %path,
                error = %error,
                "failed to delete workspace attachment immediately; retained in attachment_deletions for retry"
            );
        }
    }
}
