use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("feedbacks", |table| {
            table.id();
            table.foreign_id("project_id").constrained().cascade_on_delete();
            table.text("message");
            table.string("email").nullable();
            table.string("status");
            table.timestamps();
            table.index(["project_id", "status"]);
        })
        .await
}
