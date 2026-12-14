use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("webhook_deliveries", |table| {
            table.big_integer("dispatch_generation").default(0);
            table.index(["delivery_status", "dispatch_generation", "id"]);
        })
        .await
}
