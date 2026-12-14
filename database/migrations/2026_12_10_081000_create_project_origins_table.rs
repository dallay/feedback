use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("project_origins", |table| {
            table.id();
            table.foreign_id("project_id").constrained().cascade_on_delete();
            table.string("origin");
            table.timestamps();
            table.unique(["project_id", "origin"]);
        })
        .await
}
