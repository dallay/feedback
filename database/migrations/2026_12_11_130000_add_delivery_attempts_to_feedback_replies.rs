use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("feedback_replies", |table| {
            table.integer("delivery_attempts").default(0);
        })
        .await
}
