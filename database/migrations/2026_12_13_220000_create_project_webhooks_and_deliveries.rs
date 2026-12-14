use laravel::db::{Transaction, col};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("project_webhooks", |table| {
            table.id();
            table.foreign_id("workspace_id").constrained().cascade_on_delete();
            table.foreign_id("project_id").constrained().cascade_on_delete();
            table.string("endpoint_url").length(2048);
            table.text("secret_ciphertext");
            table.boolean("active").default(true);
            table.timestamps();
            table.unique(["project_id"]);
            table.unique(["workspace_id", "project_id"]);
            table.index(["workspace_id", "project_id"]);
        })
        .await?;

    tx.schema()
        .create("webhook_deliveries", |table| {
            table.id();
            table.foreign_id("project_webhook_id").constrained().cascade_on_delete();
            table.foreign_id("workspace_id").constrained().cascade_on_delete();
            table.foreign_id("project_id").constrained().cascade_on_delete();
            table.foreign_id("feedback_id").constrained().cascade_on_delete();
            table.string("event_type").length(64);
            table.string("category").length(32).nullable();
            table.string("previous_status").length(32).nullable();
            table.string("status").length(32);
            table.string("delivery_status").length(16).default("queued");
            table.integer("attempts").default(0);
            table.text("failure_detail").nullable();
            table.timestamp("delivery_started_at").nullable();
            table.timestamp("delivered_at").nullable();
            table.timestamps();
            table.index(["workspace_id", "project_id", "created_at"]);
            table.index(["delivery_status", "delivery_started_at"]);
            table.check(
                "webhook_deliveries_valid_event_type",
                col("event_type").is_in(["feedback.submitted", "feedback.status_changed"]),
            );
            table.check(
                "webhook_deliveries_valid_status",
                col("delivery_status").is_in(["queued", "delivered", "failed"]),
            );
        })
        .await
}
