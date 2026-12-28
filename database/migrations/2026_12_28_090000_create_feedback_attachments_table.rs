use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("feedback_attachments", |table| {
            table.id();
            table
                .foreign_id("feedback_id")
                .references("feedbacks")
                .cascade_on_delete();
            table.foreign_id("workspace_id").nullable().constrained();
            table.string("disk").length(32);
            table.string("storage_key").length(512);
            table.string("content_type").length(64);
            table.big_integer("size_bytes");
            table.integer("width");
            table.integer("height");
            table.timestamps();
            table.unique(["feedback_id"]);
            table.unique(["storage_key"]);
            table.index(["workspace_id", "feedback_id"]);
            table.index(["created_at", "id"]);
        })
        .await
}
