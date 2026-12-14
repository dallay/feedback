use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("feedback_notes", |table| {
            table.id();
            table.foreign_id("feedback_id").constrained().cascade_on_delete();
            table.text("body");
            table.timestamps();
            table.index(["feedback_id", "created_at"]);
        })
        .await
}
