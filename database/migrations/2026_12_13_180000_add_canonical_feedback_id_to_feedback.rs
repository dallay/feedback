use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("feedbacks", |table| {
            table
                .foreign_id("canonical_feedback_id")
                .nullable()
                .references("feedbacks");
            table.index(["project_id", "canonical_feedback_id"]);
        })
        .await
}
