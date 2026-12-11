use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("feedback_status_events", |table| {
            table.id();
            table.foreign_id("feedback_id").constrained().cascade_on_delete();
            table.string("previous_status").length(16);
            table.string("new_status").length(16);
            table.timestamps();
            table.index(["feedback_id", "created_at"]);
        })
        .await
}
