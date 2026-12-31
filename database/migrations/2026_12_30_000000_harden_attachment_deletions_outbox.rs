use std::collections::HashMap;

use laravel::db::{Driver, FromRow, Transaction};
use laravel::time::Timestamp;

const STATE_UPLOAD_LEASE: &str = "upload_lease";
const STATE_PENDING_DELETE: &str = "pending_delete";
const STATE_QUARANTINED: &str = "quarantined";

const PG_STATE_CHECK_CONSTRAINT: &str = "\
ALTER TABLE attachment_deletions \
ADD CONSTRAINT attachment_deletions_valid_state CHECK (\
    (state = 'quarantined' AND workspace_id IS NULL AND claim_token IS NULL AND claimed_until IS NULL) \
    OR (state IN ('upload_lease', 'pending_delete', 'claimed') AND workspace_id IS NOT NULL)\
)";

const SQLITE_STATE_INSERT_TRIGGER: &str = "\
CREATE TRIGGER attachment_deletions_valid_state_insert \
BEFORE INSERT ON attachment_deletions \
FOR EACH ROW \
WHEN NOT (\
    (NEW.state = 'quarantined' AND NEW.workspace_id IS NULL AND NEW.claim_token IS NULL AND NEW.claimed_until IS NULL) \
    OR (NEW.state IN ('upload_lease', 'pending_delete', 'claimed') AND NEW.workspace_id IS NOT NULL)\
) \
BEGIN \
    SELECT RAISE(ABORT, 'attachment_deletions_valid_state'); \
END";

const SQLITE_STATE_UPDATE_TRIGGER: &str = "\
CREATE TRIGGER attachment_deletions_valid_state_update \
BEFORE UPDATE ON attachment_deletions \
FOR EACH ROW \
WHEN NOT (\
    (NEW.state = 'quarantined' AND NEW.workspace_id IS NULL AND NEW.claim_token IS NULL AND NEW.claimed_until IS NULL) \
    OR (NEW.state IN ('upload_lease', 'pending_delete', 'claimed') AND NEW.workspace_id IS NOT NULL)\
) \
BEGIN \
    SELECT RAISE(ABORT, 'attachment_deletions_valid_state'); \
END";

#[derive(FromRow)]
struct LegacyOutboxRow {
    id: i64,
    storage_path: String,
    attempts: i32,
    next_attempt_at: Timestamp,
    created_at: Option<Timestamp>,
}

#[derive(FromRow)]
struct AttachmentOwnerRow {
    storage_path: String,
    workspace_id: i64,
    deleted_at: Option<Timestamp>,
}

fn parse_positive_id(segment: &str) -> Option<i64> {
    if segment.is_empty() || segment.starts_with('0') || !segment.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let parsed = segment.parse::<i64>().ok()?;
    (parsed > 0).then_some(parsed)
}

/// Strictly parses the canonical object key format produced by `attachment_storage::generate_object_key`:
/// `feedback-attachments/{workspace_id}/{project_id}/{40-lowercase-hex}.{png|jpg|webp}`.
fn parse_canonical_attachment_key(storage_path: &str) -> Option<i64> {
    let mut segments = storage_path.split('/');
    let prefix = segments.next()?;
    let workspace_segment = segments.next()?;
    let project_segment = segments.next()?;
    let file_name = segments.next()?;
    if segments.next().is_some() || prefix != "feedback-attachments" {
        return None;
    }

    let workspace_id = parse_positive_id(workspace_segment)?;
    let _project_id = parse_positive_id(project_segment)?;

    let (token, extension) = file_name.split_once('.')?;
    if !matches!(extension, "png" | "jpg" | "webp") {
        return None;
    }
    if token.len() != 40 || !token.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return None;
    }

    Some(workspace_id)
}

fn extract_leading_workspace_segment(storage_path: &str) -> Option<i64> {
    let mut segments = storage_path.split('/');
    if segments.next()? != "feedback-attachments" {
        return None;
    }
    parse_positive_id(segments.next()?)
}

fn classify_legacy_outbox_row(
    storage_path: &str,
    attempts: i32,
    next_attempt_at: Timestamp,
    created_at: Option<Timestamp>,
    attachment: Option<(i64, bool)>,
) -> (Option<i64>, &'static str) {
    if let Some((attachment_workspace_id, is_tombstoned)) = attachment {
        // Never delete a live non-tombstoned attachment; quarantine conflicting outbox rows.
        if !is_tombstoned || attachment_workspace_id <= 0 {
            return (None, STATE_QUARANTINED);
        }
        // Quarantine if the storage key encodes a different workspace than the attachment row.
        if extract_leading_workspace_segment(storage_path)
            .is_some_and(|key_workspace_id| key_workspace_id != attachment_workspace_id)
        {
            return (None, STATE_QUARANTINED);
        }
        return (Some(attachment_workspace_id), STATE_PENDING_DELETE);
    }

    let Some(workspace_id) = parse_canonical_attachment_key(storage_path) else {
        // Ambiguous or non-canonical key with no authoritative attachment row: quarantine
        // without deleting the row or object, and without granting broad tenant access.
        return (None, STATE_QUARANTINED);
    };

    if attempts == 0 && created_at.is_some_and(|created| next_attempt_at > created) {
        (Some(workspace_id), STATE_UPLOAD_LEASE)
    } else {
        (Some(workspace_id), STATE_PENDING_DELETE)
    }
}

/// Forward-only additive hardening of `attachment_deletions` for workspace RLS,
/// explicit claim/commit fencing, and safe backfill/quarantine of pre-hardening rows.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("attachment_deletions", |table| {
            table.big_integer("workspace_id").nullable();
            table.string("state").length(24).default(STATE_QUARANTINED);
            table.string("claim_token").length(64).nullable();
            table.timestamp("claimed_until").nullable();
            table.index(["workspace_id", "storage_path"]);
        })
        .await?;

    let legacy_rows: Vec<LegacyOutboxRow> = tx
        .query("SELECT id, storage_path, attempts, next_attempt_at, created_at FROM attachment_deletions ORDER BY id ASC")
        .select_as()
        .await?;

    if !legacy_rows.is_empty() {
        let attachment_rows: Vec<AttachmentOwnerRow> = tx
            .query("SELECT storage_path, workspace_id, deleted_at FROM feedback_attachments")
            .select_as()
            .await?;
        let attachments_by_path: HashMap<String, (i64, bool)> = attachment_rows
            .into_iter()
            .map(|row| (row.storage_path, (row.workspace_id, row.deleted_at.is_some())))
            .collect();

        for row in legacy_rows {
            let attachment = attachments_by_path.get(&row.storage_path).copied();
            let (workspace_id, state) = classify_legacy_outbox_row(
                &row.storage_path,
                row.attempts,
                row.next_attempt_at,
                row.created_at,
                attachment,
            );
            tx.query(
                "UPDATE attachment_deletions \
                 SET workspace_id = $1, state = $2, claim_token = NULL, claimed_until = NULL \
                 WHERE id = $3",
            )
            .bind(workspace_id)
            .bind(state)
            .bind(row.id)
            .statement()
            .await?;
        }
    }

    if tx.driver() == Driver::Postgres {
        tx.query("ALTER TABLE attachment_deletions ALTER COLUMN state DROP DEFAULT")
            .statement()
            .await?;
        tx.query(PG_STATE_CHECK_CONSTRAINT).statement().await?;
    } else {
        tx.query(SQLITE_STATE_INSERT_TRIGGER).statement().await?;
        tx.query(SQLITE_STATE_UPDATE_TRIGGER).statement().await?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use laravel::time::ToSpan;

    use super::*;

    const VALID_TOKEN: &str = "0123456789abcdef0123456789abcdef01234567";

    #[test]
    fn canonical_key_parser_validates_exact_format() {
        let valid = format!("feedback-attachments/42/7/{VALID_TOKEN}.png");
        assert_eq!(parse_canonical_attachment_key(&valid), Some(42));
        assert_eq!(
            parse_canonical_attachment_key(&format!("feedback-attachments/1/9/{VALID_TOKEN}.jpg")),
            Some(1)
        );
        assert_eq!(
            parse_canonical_attachment_key(&format!("feedback-attachments/999/12/{VALID_TOKEN}.webp")),
            Some(999)
        );

        // Reject non-canonical, traversal, zero/leading-zero, uppercase, or unknown-extension keys.
        assert_eq!(parse_canonical_attachment_key("legacy/orphan.png"), None);
        assert_eq!(
            parse_canonical_attachment_key(&format!("feedback-attachments/0/1/{VALID_TOKEN}.png")),
            None
        );
        assert_eq!(
            parse_canonical_attachment_key(&format!("feedback-attachments/042/1/{VALID_TOKEN}.png")),
            None
        );
        assert_eq!(
            parse_canonical_attachment_key(&format!("feedback-attachments/42/0/{VALID_TOKEN}.png")),
            None
        );
        assert_eq!(
            parse_canonical_attachment_key(&format!("feedback-attachments/42/1/{VALID_TOKEN}.svg")),
            None
        );
        assert_eq!(
            parse_canonical_attachment_key("feedback-attachments/42/1/short.png"),
            None
        );
        assert_eq!(
            parse_canonical_attachment_key(&format!("feedback-attachments/42/1/{}/extra.png", VALID_TOKEN)),
            None
        );
        assert_eq!(
            parse_canonical_attachment_key(&format!("feedback-attachments/42/1/../{VALID_TOKEN}.png")),
            None
        );
    }

    #[test]
    fn classifies_legacy_rows_safely_and_quarantines_ambiguous_entries() {
        let created = Timestamp::from_second(1_700_000_000).unwrap_or_else(|_| unreachable!());
        let later = created.checked_add(10.minutes()).unwrap_or(created);
        let canonical = format!("feedback-attachments/12/3/{VALID_TOKEN}.png");

        // 1. Tombstoned attachment -> pending_delete with validated workspace ownership.
        assert_eq!(
            classify_legacy_outbox_row(&canonical, 1, later, Some(created), Some((12, true))),
            (Some(12), STATE_PENDING_DELETE)
        );

        // 2. Active (non-tombstoned) attachment conflict -> quarantine without deleting.
        assert_eq!(
            classify_legacy_outbox_row(&canonical, 0, later, Some(created), Some((12, false))),
            (None, STATE_QUARANTINED)
        );

        // 3. Tombstoned attachment whose workspace contradicts key segment -> quarantine.
        assert_eq!(
            classify_legacy_outbox_row(&canonical, 0, created, Some(created), Some((99, true))),
            (None, STATE_QUARANTINED)
        );

        // 4. Orphaned upload lease (no attachment row, attempts=0, next_attempt_at > created_at) -> upload_lease.
        assert_eq!(
            classify_legacy_outbox_row(&canonical, 0, later, Some(created), None),
            (Some(12), STATE_UPLOAD_LEASE)
        );

        // 5. Workspace erasure pending deletion (no attachment row, next_attempt_at == created_at) -> pending_delete.
        assert_eq!(
            classify_legacy_outbox_row(&canonical, 0, created, Some(created), None),
            (Some(12), STATE_PENDING_DELETE)
        );

        // 6. Retried pending deletion (attempts > 0) -> pending_delete.
        assert_eq!(
            classify_legacy_outbox_row(&canonical, 2, later, Some(created), None),
            (Some(12), STATE_PENDING_DELETE)
        );

        // 7. Ambiguous / unparseable key with no attachment row -> quarantine.
        assert_eq!(
            classify_legacy_outbox_row("unscoped/mystery.png", 0, created, Some(created), None),
            (None, STATE_QUARANTINED)
        );
    }
}
