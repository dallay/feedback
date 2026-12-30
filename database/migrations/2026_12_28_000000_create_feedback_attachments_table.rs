use laravel::db::{Transaction, col};

const MAX_ATTACHMENT_BYTES: i64 = 5 * 1024 * 1024;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("feedback_attachments", |table| {
            table.id();
            table.foreign_id("feedback_id").constrained().cascade_on_delete();
            table.foreign_id("project_id").constrained().cascade_on_delete();
            table.foreign_id("workspace_id").constrained().cascade_on_delete();
            table.string("disk").length(32);
            table.string("storage_path").length(255);
            table.string("mime_type").length(32);
            table.big_integer("byte_size");
            table.integer("width");
            table.integer("height");
            table.timestamp("expires_at");
            table.timestamp("deleted_at").nullable();
            table.timestamps();
            table.unique(["feedback_id"]);
            table.unique(["storage_path"]);
            table.index(["workspace_id", "project_id"]);
            table.index(["expires_at"]);
            table.check(
                "feedback_attachments_valid_mime_type",
                col("mime_type").is_in(["image/png", "image/jpeg", "image/webp"]),
            );
            table.check(
                "feedback_attachments_valid_size",
                col("byte_size").gt(0) & col("byte_size").le(MAX_ATTACHMENT_BYTES),
            );
            table.check(
                "feedback_attachments_valid_dimensions",
                col("width").gt(0) & col("height").gt(0),
            );
        })
        .await?;

    // Durable object-deletion outbox decoupled from workspace/feedback cascades so
    // upload crashes, DB rollbacks, failed owner deletes, and workspace purges never
    // orphan private storage objects. `workspace_id` carries tenant ownership for RLS
    // without a foreign key cascade so workspace erasure preserves pending deletions.
    tx.schema()
        .create("attachment_deletions", |table| {
            table.id();
            table.big_integer("workspace_id");
            table.string("disk").length(32);
            table.string("storage_path").length(255);
            table.string("state").length(24);
            table.string("claim_token").length(64).nullable();
            table.timestamp("claimed_until").nullable();
            table.integer("attempts").default(0);
            table.timestamp("next_attempt_at");
            table.timestamps();
            table.unique(["storage_path"]);
            table.index(["next_attempt_at", "id"]);
            table.check(
                "attachment_deletions_valid_state",
                col("state").is_in(["upload_lease", "pending_delete", "claimed"]),
            );
        })
        .await
}
