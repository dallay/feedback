use laravel::db::Transaction;

macro_rules! ownership {
    ($child:literal, $parent:literal, $key:literal) => {
        (
            $child,
            concat!(
                "update ",
                $child,
                " set workspace_id = (select ",
                $parent,
                ".workspace_id from ",
                $parent,
                " where ",
                $parent,
                ".id = ",
                $child,
                ".",
                $key,
                ") where workspace_id is null"
            ),
        )
    };
}

// Order matters: fill project children before reading ownership from feedback.
const LABELS: &[(&str, &str)] = &[
    ownership!("project_origins", "projects", "project_id"),
    ownership!("feedbacks", "projects", "project_id"),
    ownership!("feedback_notes", "feedbacks", "feedback_id"),
    ownership!("feedback_status_events", "feedbacks", "feedback_id"),
    ownership!("feedback_replies", "feedbacks", "feedback_id"),
];

/// Expand the schema without excluding rows written by an older application process.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    for &(table_name, _) in LABELS {
        tx.schema()
            .alter(table_name, |table| {
                table.foreign_id("workspace_id").nullable().constrained();
            })
            .await?;
    }
    backfill(tx).await
}

/// Inherit ownership from the parent, never from client data or a default tenant.
pub async fn backfill(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    for &(_, statement) in LABELS {
        tx.query(statement).statement().await?;
    }
    Ok(())
}
