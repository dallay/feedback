use laravel::db::Transaction;

const INDEXES: &[(&str, &[&[&str]])] = &[
    ("project_origins", &[&["workspace_id", "project_id"]]),
    ("feedbacks", &[&["workspace_id", "project_id"]]),
    ("feedback_notes", &[&["workspace_id", "feedback_id"]]),
    ("feedback_status_events", &[&["workspace_id", "feedback_id"]]),
    (
        "feedback_replies",
        &[&["workspace_id", "status", "feedback_id"]],
    ),
    (
        "webhook_deliveries",
        &[
            &["project_id", "workspace_id"],
            &["feedback_id", "workspace_id"],
            &["project_webhook_id", "workspace_id"],
        ],
    ),
    ("feedback_attachments", &[&["project_id", "workspace_id"]]),
];

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    for &(table_name, indexes) in INDEXES {
        tx.schema()
            .alter(table_name, |table| {
                for &columns in indexes {
                    table.index(columns);
                }
            })
            .await?;
    }
    Ok(())
}
