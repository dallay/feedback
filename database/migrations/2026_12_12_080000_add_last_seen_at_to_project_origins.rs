use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("project_origins", |table| {
            table.timestamp("last_seen_at").nullable();
        })
        .await
}
