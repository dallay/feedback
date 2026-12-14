use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("feedbacks", |table| {
            table.string("category").length(16).nullable();
        })
        .await
}
