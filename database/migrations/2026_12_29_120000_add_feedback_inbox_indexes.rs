use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("feedbacks", |table| {
            table.index(["workspace_id", "created_at", "id"]);
            table.index(["project_id", "created_at", "id"]);
            table.index(["project_id", "status", "created_at", "id"]);
        })
        .await
}
