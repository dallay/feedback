use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("feedbacks", |table| {
            table.string("external_issue_url").length(512).nullable();
        })
        .await
}
