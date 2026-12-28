use laravel::db::{Transaction, col};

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
            table.timestamp("expires_at");
            table.timestamps();
            table.unique(["feedback_id"]);
            table.index(["workspace_id", "project_id"]);
            table.index(["expires_at"]);
            table.check(
                "feedback_attachments_valid_mime_type",
                col("mime_type").is_in(["image/png", "image/jpeg", "image/webp"]),
            );
            table.check("feedback_attachments_positive_size", col("byte_size").gt(0));
        })
        .await
}
