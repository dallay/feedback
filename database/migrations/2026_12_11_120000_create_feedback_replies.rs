use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("feedback_replies", |table| {
            table.id();
            table.foreign_id("feedback_id").constrained().cascade_on_delete();
            table.string("idempotency_key").length(128);
            table.string("to_email").length(254);
            table.string("subject").length(255);
            table.text("body");
            table.string("status").length(16);
            table.string("provider_message_id").length(255).nullable();
            table.text("failure_detail").nullable();
            table.timestamp("delivery_started_at").nullable();
            table.timestamp("sent_at").nullable();
            table.timestamps();
            table.unique(["feedback_id", "idempotency_key"]);
            table.index(["feedback_id", "created_at"]);
        })
        .await
}
