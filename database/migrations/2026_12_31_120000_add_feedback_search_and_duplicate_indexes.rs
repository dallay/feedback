use laravel::db::{Driver, Transaction};

const CREATE_UNGROUPED_CANDIDATES_INDEX: &str = "\
CREATE INDEX feedbacks_ungrouped_candidates_idx \
ON feedbacks (project_id, created_at DESC, id DESC) \
WHERE canonical_feedback_id IS NULL";

const ENABLE_PG_TRGM: &str = "CREATE EXTENSION IF NOT EXISTS pg_trgm";

const CREATE_MESSAGE_TRGM_INDEX: &str = "\
CREATE INDEX feedbacks_message_trgm_idx \
ON feedbacks USING gin (message gin_trgm_ops)";

const CREATE_EMAIL_TRGM_INDEX: &str = "\
CREATE INDEX feedbacks_email_trgm_idx \
ON feedbacks USING gin (email gin_trgm_ops)";

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query(CREATE_UNGROUPED_CANDIDATES_INDEX).statement().await?;

    if tx.driver() == Driver::Postgres {
        tx.query(ENABLE_PG_TRGM).statement().await?;
        tx.query(CREATE_MESSAGE_TRGM_INDEX).statement().await?;
        tx.query(CREATE_EMAIL_TRGM_INDEX).statement().await?;
    }

    Ok(())
}
