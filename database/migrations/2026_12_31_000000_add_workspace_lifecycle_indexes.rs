use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("project_origins", |table| {
            table.index(["workspace_id", "project_id"]);
        })
        .await?;

    tx.schema()
        .alter("feedbacks", |table| {
            table.index(["workspace_id", "project_id"]);
        })
        .await?;

    tx.schema()
        .alter("feedback_notes", |table| {
            table.index(["workspace_id", "feedback_id"]);
        })
        .await?;

    tx.schema()
        .alter("feedback_status_events", |table| {
            table.index(["workspace_id", "feedback_id"]);
        })
        .await?;

    tx.schema()
        .alter("feedback_replies", |table| {
            table.index(["workspace_id", "status", "feedback_id"]);
        })
        .await?;

    tx.schema()
        .alter("webhook_deliveries", |table| {
            table.index(["project_id", "workspace_id"]);
            table.index(["feedback_id", "workspace_id"]);
            table.index(["project_webhook_id", "workspace_id"]);
        })
        .await?;

    tx.schema()
        .alter("feedback_attachments", |table| {
            table.index(["project_id", "workspace_id"]);
        })
        .await
}
