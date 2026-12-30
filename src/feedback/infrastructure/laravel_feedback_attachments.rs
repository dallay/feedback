use laravel::db::{self, Condition, FromRow, col, values};
use laravel::time::{Timestamp, ToSpan};
use tracing::warn;

use crate::feedback::application::attachments::{AttachmentBinary, AttachmentRetentionStore, FeedbackAttachmentStore};
use crate::models::Project;

use super::{attachment_storage, postgres_workspace};

const PURGE_BATCH: u64 = 100;
const MAX_BACKOFF_MINUTES: i64 = 60;
const CLAIM_LEASE_SECONDS: i64 = 60;

pub(crate) const STATE_UPLOAD_LEASE: &str = "upload_lease";
pub(crate) const STATE_PENDING_DELETE: &str = "pending_delete";
const STATE_CLAIMED: &str = "claimed";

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
struct AttachmentDeleteRecord {
    id: u64,
    disk: String,
    storage_path: String,
    deleted_at: Option<Timestamp>,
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

fn generate_claim_token() -> laravel::Result<String> {
    let mut random = [0u8; 16];
    getrandom::fill(&mut random).map_err(|_| laravel::abort(500))?;
    Ok(hex::encode(random))
}

fn claimable_condition(now: Timestamp) -> Condition {
    ((col("state").eq(STATE_UPLOAD_LEASE) | col("state").eq(STATE_PENDING_DELETE)) & col("next_attempt_at").le(now))
        | (col("state").eq(STATE_CLAIMED) & col("claimed_until").le(now))
}

pub(crate) async fn enqueue_deletion_intent(
    workspace_id: u64,
    disk: &str,
    storage_path: &str,
    state: &str,
    next_attempt_at: Timestamp,
) -> laravel::Result<()> {
    let exists = db::table("attachment_deletions")
        .filter(col("workspace_id").eq(workspace_id) & col("storage_path").eq(storage_path))
        .exists()
        .await?;
    if exists {
        return Ok(());
    }
    let now = laravel::now().timestamp();
    db::table("attachment_deletions")
        .insert(values! {
            workspace_id: workspace_id,
            disk: disk,
            storage_path: storage_path,
            state: state,
            claim_token: None::<String>,
            claimed_until: None::<Timestamp>,
            attempts: 0i32,
            next_attempt_at: next_attempt_at,
            created_at: now,
            updated_at: now,
        })
        .await?;
    Ok(())
}

/// Atomically consumes an active upload lease inside the uploader's committing DB transaction.
/// Returns `Ok(true)` if the lease was still owned by the uploader (`state = 'upload_lease'`),
/// or `Ok(false)` if a recovery worker already claimed or reclaimed it.
pub(crate) async fn consume_upload_lease_in_tx(workspace_id: u64, storage_path: &str) -> laravel::Result<bool> {
    let deleted = db::table("attachment_deletions")
        .filter(
            col("workspace_id").eq(workspace_id)
                & col("storage_path").eq(storage_path)
                & col("state").eq(STATE_UPLOAD_LEASE),
        )
        .delete()
        .await?;
    Ok(deleted == 1)
}

pub(crate) async fn cleanup_aborted_upload_lease(
    workspace_id: u64,
    disk: &str,
    storage_path: &str,
) -> laravel::Result<()> {
    attachment_storage::delete_object(disk, storage_path).await?;
    let path = storage_path.to_owned();
    postgres_workspace::transaction(workspace_id, async move || {
        let _ = consume_upload_lease_in_tx(workspace_id, &path).await?;
        Ok(())
    })
    .await
}

async fn mark_workspace_deletion_retry(workspace_id: u64, storage_path: &str) -> laravel::Result<()> {
    let path = storage_path.to_owned();
    postgres_workspace::transaction(workspace_id, async move || {
        let now = laravel::now().timestamp();
        let existing = db::table("attachment_deletions")
            .select(["id", "disk", "storage_path", "attempts"])
            .filter(col("workspace_id").eq(workspace_id) & col("storage_path").eq(path.as_str()))
            .first::<PendingDeletionRecord>()
            .await?;
        if let Some(row) = existing {
            let next_attempts = row.attempts.saturating_add(1);
            let next_attempt_at = next_backoff_timestamp(now, next_attempts);
            db::table("attachment_deletions")
                .filter(col("id").eq(row.id) & col("workspace_id").eq(workspace_id))
                .update(values! {
                    attempts: next_attempts,
                    next_attempt_at: next_attempt_at,
                    updated_at: now,
                })
                .await?;
        }
        Ok(())
    })
    .await
}

async fn claim_outbox_row(row_id: u64, now: Timestamp) -> laravel::Result<Option<String>> {
    let claim_token = generate_claim_token()?;
    let claimed_until = now
        .checked_add(CLAIM_LEASE_SECONDS.seconds())
        .map_err(|_| laravel::abort(500))?;
    let token_for_tx = claim_token.clone();
    let claimed = db::transaction(async move |_| {
        db::table("attachment_deletions")
            .filter(col("id").eq(row_id) & claimable_condition(now))
            .update(values! {
                state: STATE_CLAIMED,
                claim_token: token_for_tx.as_str(),
                claimed_until: claimed_until,
                updated_at: now,
            })
            .await
    })
    .await?;

    if claimed == 1 { Ok(Some(claim_token)) } else { Ok(None) }
}

async fn complete_claimed_deletion(row: &PendingDeletionRecord, claim_token: &str) -> laravel::Result<()> {
    db::table("feedback_attachments")
        .filter(col("storage_path").eq(row.storage_path.as_str()) & col("deleted_at").is_not_null())
        .delete()
        .await?;
    db::table("attachment_deletions")
        .filter(col("id").eq(row.id) & col("claim_token").eq(claim_token))
        .delete()
        .await?;
    Ok(())
}

async fn release_claimed_deletion_with_backoff(
    row: &PendingDeletionRecord,
    claim_token: &str,
    now: Timestamp,
) -> laravel::Result<()> {
    let next_attempts = row.attempts.saturating_add(1);
    let next_attempt_at = next_backoff_timestamp(now, next_attempts);
    db::table("attachment_deletions")
        .filter(col("id").eq(row.id) & col("claim_token").eq(claim_token))
        .update(values! {
            state: STATE_PENDING_DELETE,
            claim_token: None::<String>,
            claimed_until: None::<Timestamp>,
            attempts: next_attempts,
            next_attempt_at: next_attempt_at,
            updated_at: now,
        })
        .await?;
    Ok(())
}

async fn reconcile_claimed_outbox_row(row: &PendingDeletionRecord, now: Timestamp) -> laravel::Result<bool> {
    let Some(claim_token) = claim_outbox_row(row.id, now).await? else {
        return Ok(false);
    };

    match attachment_storage::delete_object(&row.disk, &row.storage_path).await {
        Ok(()) => {
            complete_claimed_deletion(row, &claim_token).await?;
            Ok(true)
        }
        Err(error) => {
            warn!(
                deletion_id = row.id,
                disk = %row.disk,
                path = %row.storage_path,
                error = %error,
                "failed to reconcile claimed attachment deletion; releasing claim with backoff"
            );
            if let Err(release_error) = release_claimed_deletion_with_backoff(row, &claim_token, now).await {
                warn!(
                    deletion_id = row.id,
                    disk = %row.disk,
                    path = %row.storage_path,
                    error = %release_error,
                    "failed to release claimed attachment deletion after storage error"
                );
            }
            Ok(false)
        }
    }
}

impl FeedbackAttachmentStore for LaravelFeedbackAttachments {
    type Error = laravel::Error;

    async fn read_binary(&self, feedback_id: u64) -> laravel::Result<Option<AttachmentBinary>> {
        let workspace_id = self.workspace_id;
        let project_id = self.project_id;
        let now = laravel::now().timestamp();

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
                        & col("deleted_at").is_null()
                        & col("expires_at").gt(now),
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

            // Select regardless of `deleted_at` so owner retries resume an existing tombstone/outbox
            // and never return false success while bytes still remain in storage.
            let record = db::table("feedback_attachments")
                .select(["id", "disk", "storage_path", "deleted_at"])
                .filter(
                    col("feedback_id").eq(feedback_id)
                        & col("project_id").eq(project_id)
                        & col("workspace_id").eq(workspace_id),
                )
                .first::<AttachmentDeleteRecord>()
                .await?;

            let Some(record) = record else {
                return Ok(None);
            };

            let now = laravel::now().timestamp();
            if record.deleted_at.is_none() {
                db::table("feedback_attachments")
                    .filter(col("id").eq(record.id) & col("workspace_id").eq(workspace_id))
                    .update(values! { deleted_at: now, updated_at: now })
                    .await?;
            }
            enqueue_deletion_intent(
                workspace_id,
                &record.disk,
                &record.storage_path,
                STATE_PENDING_DELETE,
                now,
            )
            .await?;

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
            let _ = mark_workspace_deletion_retry(workspace_id, &path).await;
            return Err(laravel::abort(503));
        }

        postgres_workspace::transaction(workspace_id, async move || {
            db::table("feedback_attachments")
                .filter(col("id").eq(record_id) & col("workspace_id").eq(workspace_id))
                .delete()
                .await?;
            db::table("attachment_deletions")
                .filter(col("workspace_id").eq(workspace_id) & col("storage_path").eq(path.as_str()))
                .delete()
                .await?;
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
            .filter(claimable_condition(now))
            .order_by(col("next_attempt_at").asc())
            .order_by(col("id").asc())
            .limit(PURGE_BATCH)
            .get::<PendingDeletionRecord>()
            .await?;

        if batch.is_empty() {
            break;
        }

        let mut progressed = 0u64;
        for row in &batch {
            if reconcile_claimed_outbox_row(row, now).await? {
                progressed += 1;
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
        enqueue_deletion_intent(workspace_id, &row.disk, &row.storage_path, STATE_PENDING_DELETE, now).await?;
        objects.push((row.disk, row.storage_path));
    }
    Ok(objects)
}

pub(crate) async fn drain_workspace_deletions(objects: &[(String, String)]) {
    let now = laravel::now().timestamp();
    for (disk, path) in objects {
        let row = match db::table("attachment_deletions")
            .select(["id", "disk", "storage_path", "attempts"])
            .filter(col("storage_path").eq(path.as_str()))
            .first::<PendingDeletionRecord>()
            .await
        {
            Ok(Some(row)) => row,
            Ok(None) => continue,
            Err(error) => {
                warn!(
                    disk = %disk,
                    path = %path,
                    error = %error,
                    "failed to look up pending workspace attachment deletion; retained for scheduled retry"
                );
                continue;
            }
        };
        if let Err(error) = reconcile_claimed_outbox_row(&row, now).await {
            warn!(
                disk = %disk,
                path = %path,
                error = %error,
                "failed to delete workspace attachment immediately; retained in attachment_deletions for retry"
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use laravel::db::{self, col, values};
    use laravel::storage;
    use laravel::time::ToSpan;

    use super::*;

    #[laravel::test(app = crate::testing::create)]
    async fn claim_fence_prevents_worker_from_deleting_live_object_on_concurrent_commit() -> laravel::Result<()> {
        let fake_disk = storage::fake("local")?;
        let now = laravel::now().timestamp();

        // Interleaving A: worker claims expired upload lease first; uploader commit fence MUST fail
        // so the uploader rolls back and never commits a dangling live attachment.
        let path_a = "feedback-attachments/77/1/race-worker-first.png";
        fake_disk.put(path_a, b"png-bytes-a".to_vec()).await?;
        let expired_at = now.checked_sub(1.minutes()).map_err(|_| laravel::abort(500))?;
        enqueue_deletion_intent(77, "local", path_a, STATE_UPLOAD_LEASE, expired_at).await?;

        let row_a = db::table("attachment_deletions")
            .select(["id", "disk", "storage_path", "attempts"])
            .filter(col("storage_path").eq(path_a))
            .first::<PendingDeletionRecord>()
            .await?
            .ok_or_else(|| laravel::abort(500))?;

        // Worker claims the expired lease exclusively.
        let token_a = claim_outbox_row(row_a.id, now)
            .await?
            .ok_or_else(|| laravel::abort(500))?;
        // A second concurrent worker cannot claim the same row while claim lease is active.
        assert!(claim_outbox_row(row_a.id, now).await?.is_none());
        // Uploader now reaches its commit fence: MUST see false and abort its DB transaction.
        assert!(!consume_upload_lease_in_tx(77, path_a).await?);
        // Worker completes deletion cleanly.
        attachment_storage::delete_object(&row_a.disk, &row_a.storage_path).await?;
        complete_claimed_deletion(&row_a, &token_a).await?;
        fake_disk.assert_missing(path_a).await;
        assert!(
            !db::table("attachment_deletions")
                .filter(col("storage_path").eq(path_a))
                .exists()
                .await?
        );

        // Interleaving B: worker pre-selects a due upload lease row, then uploader commits first
        // and consumes the lease; worker's conditional claim MUST fail and leave the live object intact.
        let path_b = "feedback-attachments/77/1/race-uploader-first.png";
        fake_disk.put(path_b, b"png-bytes-b".to_vec()).await?;
        enqueue_deletion_intent(77, "local", path_b, STATE_UPLOAD_LEASE, expired_at).await?;

        let preselected_row_b = db::table("attachment_deletions")
            .select(["id", "disk", "storage_path", "attempts"])
            .filter(col("storage_path").eq(path_b))
            .first::<PendingDeletionRecord>()
            .await?
            .ok_or_else(|| laravel::abort(500))?;

        // Uploader commits first and consumes its upload lease atomically.
        assert!(consume_upload_lease_in_tx(77, path_b).await?);

        // Worker holding the stale pre-selected row attempts to reconcile: conditional claim fails
        // and the live object MUST remain untouched in storage!
        assert!(!reconcile_claimed_outbox_row(&preselected_row_b, now).await?);
        fake_disk.assert_exists(path_b).await;

        // Interleaving C: crashed worker claim recovery — once claimed_until expires, another worker
        // can re-claim and finish deleting the orphaned object idempotently.
        let path_c = "feedback-attachments/77/1/race-crashed-claim.png";
        fake_disk.put(path_c, b"png-bytes-c".to_vec()).await?;
        let stale_claim_until = now.checked_sub(5.seconds()).map_err(|_| laravel::abort(500))?;
        db::table("attachment_deletions")
            .insert(values! {
                workspace_id: 77i64,
                disk: "local",
                storage_path: path_c,
                state: STATE_CLAIMED,
                claim_token: "dead-worker-token",
                claimed_until: stale_claim_until,
                attempts: 0i32,
                next_attempt_at: expired_at,
                created_at: now,
                updated_at: now,
            })
            .await?;

        assert_eq!(drain_due_outbox_deletions(now).await?, 1);
        fake_disk.assert_missing(path_c).await;
        assert!(
            !db::table("attachment_deletions")
                .filter(col("storage_path").eq(path_c))
                .exists()
                .await?
        );

        Ok(())
    }
}
