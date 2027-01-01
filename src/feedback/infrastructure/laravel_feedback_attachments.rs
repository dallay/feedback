use std::collections::HashSet;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock};
use std::task::Poll;

use laravel::db::{self, Condition, FromRow, Transaction, col, values};
use laravel::time::{Timestamp, ToSpan};
use tokio::sync::Semaphore;
use tracing::warn;

use crate::feedback::application::attachments::{AttachmentBinary, AttachmentRetentionStore, FeedbackAttachmentStore};
use crate::models::Project;

use super::{attachment_storage, postgres_workspace};

const PURGE_BATCH: u64 = 100;
const MAX_CONCURRENT_STORAGE_DELETES: usize = 16;
const MAX_BACKOFF_MINUTES: i64 = 60;
const CLAIM_LEASE_SECONDS: i64 = 60;

static STORAGE_DELETE_SEMAPHORE: LazyLock<Arc<Semaphore>> =
    LazyLock::new(|| Arc::new(Semaphore::new(MAX_CONCURRENT_STORAGE_DELETES)));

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

#[derive(Clone, FromRow)]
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

fn current_timestamp() -> Timestamp {
    laravel::now().timestamp()
}

#[cfg(test)]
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

async fn claim_outbox_wave(
    rows: &[PendingDeletionRecord],
    claim_token: &str,
    now: Timestamp,
) -> laravel::Result<Vec<PendingDeletionRecord>> {
    if rows.is_empty() {
        return Ok(Vec::new());
    }

    let claimed_until = now
        .checked_add(CLAIM_LEASE_SECONDS.seconds())
        .map_err(|_| laravel::abort(500))?;
    let ids: Vec<u64> = rows.iter().map(|row| row.id).collect();
    let expected = u64::try_from(ids.len()).map_err(|_| laravel::abort(500))?;
    let token_for_tx = claim_token.to_owned();
    let ids_for_tx = ids.clone();

    let claimed = db::transaction(async move |_| {
        db::table("attachment_deletions")
            .filter(col("id").is_in(ids_for_tx) & claimable_condition(now))
            .update(values! {
                state: STATE_CLAIMED,
                claim_token: token_for_tx.as_str(),
                claimed_until: claimed_until,
                updated_at: now,
            })
            .await
    })
    .await?;

    if claimed == 0 {
        return Ok(Vec::new());
    }
    if claimed == expected {
        return Ok(rows.to_vec());
    }

    let claimed_ids: HashSet<u64> = db::table("attachment_deletions")
        .filter(col("id").is_in(ids) & col("state").eq(STATE_CLAIMED) & col("claim_token").eq(claim_token))
        .pluck::<u64>("id")
        .await?
        .into_iter()
        .collect();

    Ok(rows
        .iter()
        .filter(|row| claimed_ids.contains(&row.id))
        .cloned()
        .collect())
}

/// Atomically completes a claimed outbox deletion inside one DB transaction,
/// strictly fenced to the worker's active `claim_token`. If another worker
/// already reclaimed or completed the row, returns `Ok(false)` without touching
/// `feedback_attachments`.
async fn complete_claimed_deletion(row: &PendingDeletionRecord, claim_token: &str) -> laravel::Result<bool> {
    let row_id = row.id;
    let storage_path = row.storage_path.clone();
    let token = claim_token.to_owned();
    db::transaction(async move |_| {
        let deleted_outbox = db::table("attachment_deletions")
            .filter(col("id").eq(row_id) & col("state").eq(STATE_CLAIMED) & col("claim_token").eq(token.as_str()))
            .delete()
            .await?;
        if deleted_outbox != 1 {
            return Ok(false);
        }
        db::table("feedback_attachments")
            .filter(col("storage_path").eq(storage_path.as_str()) & col("deleted_at").is_not_null())
            .delete()
            .await?;
        Ok(true)
    })
    .await
}

/// Atomically completes a batch of claimed outbox deletions with bulk `is_in`
/// deletes fenced to `claim_token`. If a stale-lease race reduces the affected
/// row count below `succeeded.len()`, rolls back the bulk transaction and falls
/// back to per-row fenced completion so stolen rows are never touched.
async fn complete_claimed_batch(succeeded: &[PendingDeletionRecord], claim_token: &str) -> laravel::Result<u64> {
    if succeeded.is_empty() {
        return Ok(0);
    }

    let expected = u64::try_from(succeeded.len()).map_err(|_| laravel::abort(500))?;
    let ids: Vec<u64> = succeeded.iter().map(|row| row.id).collect();
    let paths: Vec<String> = succeeded.iter().map(|row| row.storage_path.clone()).collect();
    let token = claim_token.to_owned();
    let fence_mismatch = Arc::new(AtomicBool::new(false));
    let mismatch_flag = Arc::clone(&fence_mismatch);

    let bulk_result = db::transaction(async move |_| {
        let deleted_outbox = db::table("attachment_deletions")
            .filter(col("id").is_in(ids) & col("state").eq(STATE_CLAIMED) & col("claim_token").eq(token.as_str()))
            .delete()
            .await?;
        if deleted_outbox != expected {
            mismatch_flag.store(true, Ordering::SeqCst);
            return Err(laravel::abort(409));
        }
        db::table("feedback_attachments")
            .filter(col("storage_path").is_in(paths) & col("deleted_at").is_not_null())
            .delete()
            .await?;
        Ok(deleted_outbox)
    })
    .await;

    match bulk_result {
        Ok(deleted) => Ok(deleted),
        Err(_) if fence_mismatch.load(Ordering::SeqCst) => {
            let mut completed = 0u64;
            for row in succeeded {
                if complete_claimed_deletion(row, claim_token).await? {
                    completed += 1;
                }
            }
            Ok(completed)
        }
        Err(error) => Err(error),
    }
}

async fn release_claimed_deletion_with_backoff(
    row: &PendingDeletionRecord,
    claim_token: &str,
    failed_at: Timestamp,
) -> laravel::Result<bool> {
    let next_attempts = row.attempts.saturating_add(1);
    let next_attempt_at = next_backoff_timestamp(failed_at, next_attempts);
    let updated = db::table("attachment_deletions")
        .filter(col("id").eq(row.id) & col("state").eq(STATE_CLAIMED) & col("claim_token").eq(claim_token))
        .update(values! {
            state: STATE_PENDING_DELETE,
            claim_token: None::<String>,
            claimed_until: None::<Timestamp>,
            attempts: next_attempts,
            next_attempt_at: next_attempt_at,
            updated_at: failed_at,
        })
        .await?;
    Ok(updated == 1)
}

async fn join_all<T, F>(futures: Vec<F>) -> Vec<T>
where
    F: Future<Output = T>,
{
    let mut pending: Vec<Option<Pin<Box<F>>>> = futures.into_iter().map(|fut| Some(Box::pin(fut))).collect();
    let mut results: Vec<Option<T>> = (0..pending.len()).map(|_| None).collect();
    let mut remaining = pending.len();

    std::future::poll_fn(|cx| {
        for (slot, result_slot) in pending.iter_mut().zip(results.iter_mut()) {
            if let Some(fut) = slot.as_mut()
                && let Poll::Ready(value) = fut.as_mut().poll(cx)
            {
                *slot = None;
                *result_slot = Some(value);
                remaining -= 1;
            }
        }
        if remaining == 0 { Poll::Ready(()) } else { Poll::Pending }
    })
    .await;

    results.into_iter().flatten().collect()
}

async fn delete_batch_concurrently<Item, Clock, DeleteFn, DeleteFut, DiskPathFn>(
    items: Vec<Item>,
    semaphore: &Arc<Semaphore>,
    clock: &Clock,
    mut disk_and_path: DiskPathFn,
    delete_object: &mut DeleteFn,
) -> Vec<(Item, Result<(), (laravel::Error, Timestamp)>)>
where
    Clock: Fn() -> Timestamp,
    DiskPathFn: FnMut(&Item) -> (String, String),
    DeleteFn: FnMut(String, String) -> DeleteFut,
    DeleteFut: Future<Output = laravel::Result<()>>,
{
    let futures: Vec<_> = items
        .into_iter()
        .map(|item| {
            let semaphore = Arc::clone(semaphore);
            let (disk, path) = disk_and_path(&item);
            let fut = delete_object(disk, path);
            async move {
                let Ok(_permit) = semaphore.acquire_owned().await else {
                    return (item, Err((laravel::abort(503), clock())));
                };
                match fut.await {
                    Ok(()) => (item, Ok(())),
                    Err(error) => (item, Err((error, clock()))),
                }
            }
        })
        .collect();
    join_all(futures).await
}

#[cfg(test)]
async fn reconcile_claimed_outbox_row_with<Clock, DeleteFn, DeleteFut>(
    row: &PendingDeletionRecord,
    clock: &Clock,
    delete_object: &mut DeleteFn,
) -> laravel::Result<bool>
where
    Clock: Fn() -> Timestamp,
    DeleteFn: FnMut(String, String) -> DeleteFut,
    DeleteFut: Future<Output = laravel::Result<()>>,
{
    let claim_now = clock();
    let Some(claim_token) = claim_outbox_row(row.id, claim_now).await? else {
        return Ok(false);
    };

    match delete_object(row.disk.clone(), row.storage_path.clone()).await {
        Ok(()) => complete_claimed_deletion(row, &claim_token).await,
        Err(error) => {
            let failed_at = clock();
            warn!(
                deletion_id = row.id,
                disk = %row.disk,
                path = %row.storage_path,
                error = %error,
                "failed to reconcile claimed attachment deletion; releasing claim with backoff"
            );
            if let Err(release_error) = release_claimed_deletion_with_backoff(row, &claim_token, failed_at).await {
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

#[cfg(test)]
async fn reconcile_claimed_outbox_row(row: &PendingDeletionRecord) -> laravel::Result<bool> {
    reconcile_claimed_outbox_row_with(row, &current_timestamp, &mut |disk, path| async move {
        attachment_storage::delete_object(&disk, &path).await
    })
    .await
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

async fn drain_due_outbox_deletions_with_concurrency<Clock, DeleteFn, DeleteFut>(
    clock: &Clock,
    semaphore: &Arc<Semaphore>,
    wave_size: usize,
    delete_object: &mut DeleteFn,
) -> laravel::Result<u64>
where
    Clock: Fn() -> Timestamp,
    DeleteFn: FnMut(String, String) -> DeleteFut,
    DeleteFut: Future<Output = laravel::Result<()>>,
{
    let wave_size = wave_size.max(1);
    let mut purged = 0u64;
    loop {
        let query_now = clock();
        let batch = db::table("attachment_deletions")
            .select(["id", "disk", "storage_path", "attempts"])
            .filter(claimable_condition(query_now))
            .order_by(col("next_attempt_at").asc())
            .order_by(col("id").asc())
            .limit(PURGE_BATCH)
            .get::<PendingDeletionRecord>()
            .await?;

        if batch.is_empty() {
            break;
        }

        let batch_claim_token = generate_claim_token()?;
        let mut succeeded: Vec<PendingDeletionRecord> = Vec::with_capacity(batch.len());
        let mut failed: Vec<(PendingDeletionRecord, Timestamp)> = Vec::new();

        for chunk in batch.chunks(wave_size) {
            let claim_now = clock();
            let claimed_rows = claim_outbox_wave(chunk, &batch_claim_token, claim_now).await?;
            if claimed_rows.is_empty() {
                continue;
            }

            let outcomes = delete_batch_concurrently(
                claimed_rows,
                semaphore,
                clock,
                |row| (row.disk.clone(), row.storage_path.clone()),
                delete_object,
            )
            .await;

            for (row, outcome) in outcomes {
                match outcome {
                    Ok(()) => succeeded.push(row),
                    Err((error, failed_at)) => {
                        warn!(
                            deletion_id = row.id,
                            disk = %row.disk,
                            path = %row.storage_path,
                            error = %error,
                            "failed to reconcile claimed attachment deletion; releasing claim with backoff"
                        );
                        failed.push((row, failed_at));
                    }
                }
            }
        }

        let progressed = complete_claimed_batch(&succeeded, &batch_claim_token).await?;

        for (row, failed_at) in failed {
            if let Err(release_error) = release_claimed_deletion_with_backoff(&row, &batch_claim_token, failed_at).await
            {
                warn!(
                    deletion_id = row.id,
                    disk = %row.disk,
                    path = %row.storage_path,
                    error = %release_error,
                    "failed to release claimed attachment deletion after storage error"
                );
            }
        }

        purged += progressed;
        if progressed == 0 {
            break;
        }
    }
    Ok(purged)
}

#[cfg(test)]
async fn drain_due_outbox_deletions_with<Clock, DeleteFn, DeleteFut>(
    clock: &Clock,
    delete_object: &mut DeleteFn,
) -> laravel::Result<u64>
where
    Clock: Fn() -> Timestamp,
    DeleteFn: FnMut(String, String) -> DeleteFut,
    DeleteFut: Future<Output = laravel::Result<()>>,
{
    let sequential_semaphore = Arc::new(Semaphore::new(1));
    drain_due_outbox_deletions_with_concurrency(clock, &sequential_semaphore, 1, delete_object).await
}

pub(crate) async fn drain_due_outbox_deletions() -> laravel::Result<u64> {
    drain_due_outbox_deletions_with_concurrency(
        &current_timestamp,
        &STORAGE_DELETE_SEMAPHORE,
        MAX_CONCURRENT_STORAGE_DELETES,
        &mut |disk, path| async move { attachment_storage::delete_object(&disk, &path).await },
    )
    .await
}

async fn purge_expired_active_attachments() -> laravel::Result<u64> {
    let mut purged = 0u64;
    loop {
        let query_now = current_timestamp();
        let batch = db::table("feedback_attachments")
            .select(["id", "disk", "storage_path", "mime_type"])
            .filter(col("expires_at").le(query_now) & col("deleted_at").is_null())
            .order_by(col("expires_at").asc())
            .order_by(col("id").asc())
            .limit(PURGE_BATCH)
            .get::<AttachmentRecord>()
            .await?;

        if batch.is_empty() {
            break;
        }

        let outcomes = delete_batch_concurrently(
            batch,
            &STORAGE_DELETE_SEMAPHORE,
            &current_timestamp,
            |record| (record.disk.clone(), record.storage_path.clone()),
            &mut |disk, path| async move { attachment_storage::delete_object(&disk, &path).await },
        )
        .await;

        let mut succeeded_ids = Vec::with_capacity(outcomes.len());
        for (record, outcome) in outcomes {
            match outcome {
                Ok(()) => succeeded_ids.push(record.id),
                Err((error, _failed_at)) => {
                    warn!(
                        attachment_id = record.id,
                        disk = %record.disk,
                        path = %record.storage_path,
                        error = %error,
                        "failed to purge expired attachment file from storage; leaving metadata for retry"
                    );
                }
            }
        }

        let deleted_in_batch = if succeeded_ids.is_empty() {
            0
        } else {
            db::table("feedback_attachments")
                .filter(col("id").is_in(succeeded_ids))
                .delete()
                .await?
        };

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
        let reconciled = drain_due_outbox_deletions().await?;
        let expired = purge_expired_active_attachments().await?;
        Ok(reconciled + expired)
    }
}

pub(crate) async fn enqueue_workspace_objects_in_tx(
    tx: &mut Transaction<'_>,
    workspace_id: u64,
) -> laravel::Result<u64> {
    let now = current_timestamp();
    let workspace_id = i64::try_from(workspace_id).map_err(|_| laravel::abort(500))?;
    let result = tx
        .query(
            "INSERT INTO attachment_deletions (\
                workspace_id, disk, storage_path, state, claim_token, claimed_until, \
                attempts, next_attempt_at, created_at, updated_at\
             ) \
             SELECT workspace_id, disk, storage_path, $1, NULL, NULL, 0, $2, $3, $4 \
             FROM feedback_attachments \
             WHERE workspace_id = $5 \
             ON CONFLICT (storage_path) DO NOTHING",
        )
        .bind(STATE_PENDING_DELETE)
        .bind(now)
        .bind(now)
        .bind(now)
        .bind(workspace_id)
        .statement()
        .await?;
    Ok(result.rows_affected())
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
        assert!(complete_claimed_deletion(&row_a, &token_a).await?);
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
        assert!(!reconcile_claimed_outbox_row(&preselected_row_b).await?);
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

        assert_eq!(drain_due_outbox_deletions().await?, 1);
        fake_disk.assert_missing(path_c).await;
        assert!(
            !db::table("attachment_deletions")
                .filter(col("storage_path").eq(path_c))
                .exists()
                .await?
        );

        Ok(())
    }

    #[derive(FromRow)]
    struct ClaimInspection {
        state: String,
        claim_token: Option<String>,
        claimed_until: Option<Timestamp>,
        attempts: i32,
        next_attempt_at: Timestamp,
    }

    #[laravel::test(app = crate::testing::create)]
    async fn slow_batch_uses_fresh_claim_and_backoff_clocks_and_blocks_overlapping_worker() -> laravel::Result<()> {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicI64, Ordering};

        let fake_disk = storage::fake("local")?;
        let base_time =
            Timestamp::from_second(laravel::now().timestamp().as_second()).map_err(|_| laravel::abort(500))?;
        let offset_secs = Arc::new(AtomicI64::new(0));
        let clock = {
            let offset_secs = Arc::clone(&offset_secs);
            move || {
                base_time
                    .checked_add(offset_secs.load(Ordering::SeqCst).seconds())
                    .expect("valid test timestamp")
            }
        };

        let path_slow = "feedback-attachments/88/1/slow-item-1.png";
        let path_second = "feedback-attachments/88/1/fresh-item-2.png";
        let path_fail = "feedback-attachments/88/1/fail-item-3.png";
        fake_disk.put(path_slow, b"slow".to_vec()).await?;
        fake_disk.put(path_second, b"second".to_vec()).await?;
        fake_disk.put(path_fail, b"fail".to_vec()).await?;

        let due_1 = base_time.checked_sub(3.seconds()).map_err(|_| laravel::abort(500))?;
        let due_2 = base_time.checked_sub(2.seconds()).map_err(|_| laravel::abort(500))?;
        let due_3 = base_time.checked_sub(1.seconds()).map_err(|_| laravel::abort(500))?;
        enqueue_deletion_intent(88, "local", path_slow, STATE_PENDING_DELETE, due_1).await?;
        enqueue_deletion_intent(88, "local", path_second, STATE_PENDING_DELETE, due_2).await?;
        enqueue_deletion_intent(88, "local", path_fail, STATE_PENDING_DELETE, due_3).await?;

        let second_row = db::table("attachment_deletions")
            .select(["id", "disk", "storage_path", "attempts"])
            .filter(col("storage_path").eq(path_second))
            .first::<PendingDeletionRecord>()
            .await?
            .ok_or_else(|| laravel::abort(500))?;

        let offset_for_delete = Arc::clone(&offset_secs);
        let second_row_id = second_row.id;
        let purged = drain_due_outbox_deletions_with(&clock, &mut |disk, path| {
            let offset_for_delete = Arc::clone(&offset_for_delete);
            async move {
                if path == path_slow {
                    // Simulate an earlier slow batch section exceeding CLAIM_LEASE_SECONDS (60s).
                    offset_for_delete.fetch_add(75, Ordering::SeqCst);
                    attachment_storage::delete_object(&disk, &path).await
                } else if path == path_second {
                    // Item 2 was claimed AFTER the 75s delay; its lease MUST be computed from
                    // the fresh clock (base + 75 + 60 = base + 135), NOT stale base + 60.
                    let now_at_second = base_time
                        .checked_add(offset_for_delete.load(Ordering::SeqCst).seconds())
                        .map_err(|_| laravel::abort(500))?;
                    let inspected = db::table("attachment_deletions")
                        .select(["state", "claim_token", "claimed_until", "attempts", "next_attempt_at"])
                        .filter(col("id").eq(second_row_id))
                        .first::<ClaimInspection>()
                        .await?
                        .ok_or_else(|| laravel::abort(500))?;
                    let expected_until = now_at_second
                        .checked_add(CLAIM_LEASE_SECONDS.seconds())
                        .map_err(|_| laravel::abort(500))?;
                    assert_eq!(inspected.state, STATE_CLAIMED);
                    assert_eq!(inspected.claimed_until, Some(expected_until));

                    // An overlapping worker running at the current clock MUST NOT steal item 2's active lease.
                    assert!(claim_outbox_row(second_row_id, now_at_second).await?.is_none());

                    attachment_storage::delete_object(&disk, &path).await
                } else if path == path_fail {
                    // Simulate a 10s storage failure; retry backoff MUST be anchored to actual
                    // failure time (base + 85s), not batch start (base) or claim time (base + 75s).
                    offset_for_delete.fetch_add(10, Ordering::SeqCst);
                    Err(laravel::abort(503))
                } else {
                    attachment_storage::delete_object(&disk, &path).await
                }
            }
        })
        .await?;

        assert_eq!(purged, 2);
        fake_disk.assert_missing(path_slow).await;
        fake_disk.assert_missing(path_second).await;
        fake_disk.assert_exists(path_fail).await;

        let failed_row = db::table("attachment_deletions")
            .select(["state", "claim_token", "claimed_until", "attempts", "next_attempt_at"])
            .filter(col("storage_path").eq(path_fail))
            .first::<ClaimInspection>()
            .await?
            .ok_or_else(|| laravel::abort(500))?;
        let actual_failure_time = base_time.checked_add(85.seconds()).map_err(|_| laravel::abort(500))?;
        assert_eq!(failed_row.state, STATE_PENDING_DELETE);
        assert_eq!(failed_row.claim_token, None);
        assert_eq!(failed_row.claimed_until, None);
        assert_eq!(failed_row.attempts, 1);
        assert_eq!(
            failed_row.next_attempt_at,
            next_backoff_timestamp(actual_failure_time, 1)
        );

        Ok(())
    }

    #[laravel::test(app = crate::testing::create)]
    async fn stale_worker_completion_and_release_are_fenced_to_claim_token_in_single_transaction() -> laravel::Result<()>
    {
        use crate::models::{Feedback, Project};
        use laravel::model::create;

        let workspace_id = db::table("workspaces")
            .insert_get_id(
                values! { name: "Fence Test Workspace", slug: "fence-test-workspace" },
                "id",
            )
            .await?;
        let workspace_id = u64::try_from(workspace_id).map_err(|_| laravel::abort(500))?;
        let project = create!(Project {
            workspace_id: Some(workspace_id),
            name: "Fence Test Project",
        })
        .await?;
        let feedback = create!(Feedback {
            project_id: project.id,
            workspace_id: Some(workspace_id),
            message: "Bug with tombstoned screenshot",
            category: Some("bug".to_owned()),
            status: "new",
        })
        .await?;

        let t0 = laravel::now().timestamp();
        let path = format!(
            "feedback-attachments/{workspace_id}/{}/fenced-completion.png",
            project.id
        );
        db::table("feedback_attachments")
            .insert(values! {
                feedback_id: feedback.id,
                project_id: project.id,
                workspace_id: workspace_id,
                disk: "local",
                storage_path: path.as_str(),
                mime_type: "image/png",
                byte_size: 128i64,
                width: 10i32,
                height: 10i32,
                expires_at: t0.checked_add(3600.seconds()).map_err(|_| laravel::abort(500))?,
                deleted_at: Some(t0),
                created_at: t0,
                updated_at: t0,
            })
            .await?;
        enqueue_deletion_intent(workspace_id, "local", &path, STATE_PENDING_DELETE, t0).await?;

        let row = db::table("attachment_deletions")
            .select(["id", "disk", "storage_path", "attempts"])
            .filter(col("storage_path").eq(path.as_str()))
            .first::<PendingDeletionRecord>()
            .await?
            .ok_or_else(|| laravel::abort(500))?;

        // Worker A claims at t0.
        let token_a = claim_outbox_row(row.id, t0).await?.ok_or_else(|| laravel::abort(500))?;

        // Lease expires at t0 + 60s; Worker B reclaims at t0 + 65s.
        let t_reclaim = t0.checked_add(65.seconds()).map_err(|_| laravel::abort(500))?;
        let token_b = claim_outbox_row(row.id, t_reclaim)
            .await?
            .ok_or_else(|| laravel::abort(500))?;
        assert_ne!(token_a, token_b);

        // Stale Worker A attempts completion with token_a: MUST fail its fence and leave BOTH
        // `feedback_attachments` and Worker B's `attachment_deletions` row intact.
        assert!(!complete_claimed_deletion(&row, &token_a).await?);
        assert!(
            db::table("feedback_attachments")
                .filter(col("storage_path").eq(path.as_str()))
                .exists()
                .await?
        );
        let after_stale_complete = db::table("attachment_deletions")
            .select(["state", "claim_token", "claimed_until", "attempts", "next_attempt_at"])
            .filter(col("id").eq(row.id))
            .first::<ClaimInspection>()
            .await?
            .ok_or_else(|| laravel::abort(500))?;
        assert_eq!(after_stale_complete.state, STATE_CLAIMED);
        assert_eq!(after_stale_complete.claim_token.as_deref(), Some(token_b.as_str()));

        // Stale Worker A also cannot release Worker B's active claim.
        let t_release = t0.checked_add(66.seconds()).map_err(|_| laravel::abort(500))?;
        assert!(!release_claimed_deletion_with_backoff(&row, &token_a, t_release).await?);
        let after_stale_release = db::table("attachment_deletions")
            .select(["state", "claim_token", "claimed_until", "attempts", "next_attempt_at"])
            .filter(col("id").eq(row.id))
            .first::<ClaimInspection>()
            .await?
            .ok_or_else(|| laravel::abort(500))?;
        assert_eq!(after_stale_release.state, STATE_CLAIMED);
        assert_eq!(after_stale_release.claim_token.as_deref(), Some(token_b.as_str()));

        // Worker B completes with its valid claim token_b: atomically deletes both rows.
        assert!(complete_claimed_deletion(&row, &token_b).await?);
        assert!(
            !db::table("attachment_deletions")
                .filter(col("id").eq(row.id))
                .exists()
                .await?
        );
        assert!(
            !db::table("feedback_attachments")
                .filter(col("storage_path").eq(path.as_str()))
                .exists()
                .await?
        );

        Ok(())
    }

    #[laravel::test(app = crate::testing::create)]
    async fn bounded_concurrency_drainer_runs_in_parallel_within_semaphore_limit_and_bulk_completes()
    -> laravel::Result<()> {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::time::Duration;

        let fake_disk = storage::fake("local")?;
        let now = laravel::now().timestamp();
        let due_at = now.checked_sub(5.seconds()).map_err(|_| laravel::abort(500))?;
        let total = 32usize;
        let concurrency_limit = 8usize;

        let mut paths = Vec::with_capacity(total);
        for index in 0..total {
            let path = format!("feedback-attachments/91/1/parallel-{index}.png");
            fake_disk.put(&path, b"png-bytes".to_vec()).await?;
            enqueue_deletion_intent(91, "local", &path, STATE_PENDING_DELETE, due_at).await?;
            paths.push(path);
        }

        let in_flight = Arc::new(AtomicUsize::new(0));
        let max_in_flight = Arc::new(AtomicUsize::new(0));
        let semaphore = Arc::new(Semaphore::new(concurrency_limit));

        let in_flight_ref = Arc::clone(&in_flight);
        let max_in_flight_ref = Arc::clone(&max_in_flight);
        let purged = drain_due_outbox_deletions_with_concurrency(
            &current_timestamp,
            &semaphore,
            concurrency_limit,
            &mut |disk, path| {
                let in_flight_ref = Arc::clone(&in_flight_ref);
                let max_in_flight_ref = Arc::clone(&max_in_flight_ref);
                async move {
                    let current = in_flight_ref.fetch_add(1, Ordering::SeqCst) + 1;
                    max_in_flight_ref.fetch_max(current, Ordering::SeqCst);
                    tokio::time::sleep(Duration::from_millis(15)).await;
                    let result = attachment_storage::delete_object(&disk, &path).await;
                    in_flight_ref.fetch_sub(1, Ordering::SeqCst);
                    result
                }
            },
        )
        .await?;

        assert_eq!(purged, u64::try_from(total).map_err(|_| laravel::abort(500))?);
        let observed_max = max_in_flight.load(Ordering::SeqCst);
        assert!(
            observed_max > 1,
            "expected concurrent storage deletes, observed max_in_flight={observed_max}"
        );
        assert!(
            observed_max <= concurrency_limit,
            "observed max_in_flight={observed_max} exceeded semaphore limit {concurrency_limit}"
        );
        for path in &paths {
            fake_disk.assert_missing(path).await;
        }
        assert_eq!(
            db::table("attachment_deletions")
                .filter(col("workspace_id").eq(91i64))
                .count()
                .await?,
            0
        );

        Ok(())
    }

    #[laravel::test(app = crate::testing::create)]
    async fn complete_claimed_batch_falls_back_to_per_row_fence_when_one_row_is_reclaimed() -> laravel::Result<()> {
        use crate::models::{Feedback, Project};
        use laravel::model::create;

        let workspace_id = db::table("workspaces")
            .insert_get_id(
                values! { name: "Batch Fence Workspace", slug: "batch-fence-workspace" },
                "id",
            )
            .await?;
        let workspace_id = u64::try_from(workspace_id).map_err(|_| laravel::abort(500))?;
        let project = create!(Project {
            workspace_id: Some(workspace_id),
            name: "Batch Fence Project",
        })
        .await?;

        let t0 = laravel::now().timestamp();
        let expires_at = t0.checked_add(3600.seconds()).map_err(|_| laravel::abort(500))?;
        let mut paths = Vec::new();
        for index in 0..3usize {
            let feedback = create!(Feedback {
                project_id: project.id,
                workspace_id: Some(workspace_id),
                message: format!("Tombstoned screenshot {index}"),
                category: Some("bug".to_owned()),
                status: "new",
            })
            .await?;
            let path = format!(
                "feedback-attachments/{workspace_id}/{}/batch-fence-{index}.png",
                project.id
            );
            db::table("feedback_attachments")
                .insert(values! {
                    feedback_id: feedback.id,
                    project_id: project.id,
                    workspace_id: workspace_id,
                    disk: "local",
                    storage_path: path.as_str(),
                    mime_type: "image/png",
                    byte_size: 128i64,
                    width: 10i32,
                    height: 10i32,
                    expires_at: expires_at,
                    deleted_at: Some(t0),
                    created_at: t0,
                    updated_at: t0,
                })
                .await?;
            enqueue_deletion_intent(workspace_id, "local", &path, STATE_PENDING_DELETE, t0).await?;
            paths.push(path);
        }

        let rows = db::table("attachment_deletions")
            .select(["id", "disk", "storage_path", "attempts"])
            .filter(col("workspace_id").eq(workspace_id))
            .order_by(col("id").asc())
            .get::<PendingDeletionRecord>()
            .await?;
        assert_eq!(rows.len(), 3);

        let token_a = generate_claim_token()?;
        let claimed = claim_outbox_wave(&rows, &token_a, t0).await?;
        assert_eq!(claimed.len(), 3);

        // Worker B reclaims row[1] after Worker A's lease expires.
        let t_reclaim = t0.checked_add(65.seconds()).map_err(|_| laravel::abort(500))?;
        let token_b = claim_outbox_row(rows[1].id, t_reclaim)
            .await?
            .ok_or_else(|| laravel::abort(500))?;
        assert_ne!(token_a, token_b);

        // Worker A attempts bulk completion: must complete only rows 0 and 2, leaving row 1 intact.
        let completed = complete_claimed_batch(&claimed, &token_a).await?;
        assert_eq!(completed, 2);

        assert!(
            !db::table("attachment_deletions")
                .filter(col("id").eq(rows[0].id))
                .exists()
                .await?
        );
        assert!(
            !db::table("attachment_deletions")
                .filter(col("id").eq(rows[2].id))
                .exists()
                .await?
        );
        assert!(
            !db::table("feedback_attachments")
                .filter(col("storage_path").eq(paths[0].as_str()))
                .exists()
                .await?
        );
        assert!(
            !db::table("feedback_attachments")
                .filter(col("storage_path").eq(paths[2].as_str()))
                .exists()
                .await?
        );

        // Stolen row 1 and its tombstone MUST remain intact under Worker B's claim.
        assert!(
            db::table("feedback_attachments")
                .filter(col("storage_path").eq(paths[1].as_str()))
                .exists()
                .await?
        );
        let inspected = db::table("attachment_deletions")
            .select(["state", "claim_token", "claimed_until", "attempts", "next_attempt_at"])
            .filter(col("id").eq(rows[1].id))
            .first::<ClaimInspection>()
            .await?
            .ok_or_else(|| laravel::abort(500))?;
        assert_eq!(inspected.state, STATE_CLAIMED);
        assert_eq!(inspected.claim_token.as_deref(), Some(token_b.as_str()));

        Ok(())
    }
}
