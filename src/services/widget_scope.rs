use laravel::db::{self, Builder, Driver, FromRow, col};
use laravel::http::Request;

use super::workspace_activity;

/// The public project ID is a locator; only the project's exact saved origin can open this scope.
#[derive(Clone, FromRow)]
pub(crate) struct WidgetScope {
    pub(crate) workspace_id: u64,
    pub(crate) project_id: u64,
    pub(crate) origin_id: u64,
}

impl WidgetScope {
    fn query() -> Builder {
        db::table("project_origins")
            .join("projects", col("project_origins.project_id").eq(col("projects.id")))
            .join("workspaces", col("projects.workspace_id").eq(col("workspaces.id")))
            .filter(col("workspaces.archived_at").is_null())
            .select([
                col("projects.workspace_id").alias("workspace_id"),
                col("projects.id").alias("project_id"),
                col("project_origins.id").alias("origin_id"),
            ])
    }

    pub(crate) async fn resolve(project_id: u64, origin: &str) -> laravel::Result<Option<Self>> {
        with_public_project(project_id, async || {
            Self::query()
                .filter(col("projects.id").eq(project_id))
                .filter(col("project_origins.origin").eq(origin))
                .first()
                .await
        })
        .await
    }

    pub(crate) fn from_request(request: &Request, project_id: u64) -> laravel::Result<Self> {
        request
            .extension::<Self>()
            .filter(|scope| scope.project_id == project_id)
            .cloned()
            .ok_or_else(|| laravel::abort(403))
    }

    /// Recheck the authorized mapping inside the write transaction.
    pub(crate) async fn lock(&self, origin: &str) -> laravel::Result<()> {
        if !workspace_activity::lock_active(self.workspace_id).await? {
            return Err(laravel::abort(403));
        }
        Self::query()
            .filter(col("projects.id").eq(self.project_id))
            .filter(col("projects.workspace_id").eq(self.workspace_id))
            .filter(col("project_origins.id").eq(self.origin_id))
            .filter(col("project_origins.origin").eq(origin))
            .lock_for_update()
            .first::<Self>()
            .await?
            .ok_or_else(|| laravel::abort(403))?;
        Ok(())
    }
}

/// Limit public configuration lookups to one project on PostgreSQL. This is a
/// locator for public metadata, never a workspace credential or write scope.
pub(crate) async fn with_public_project<T>(
    project_id: u64,
    read_public_metadata: impl AsyncFnOnce() -> laravel::Result<T>,
) -> laravel::Result<T> {
    if db::default_connection()?.driver() != Driver::Postgres {
        return read_public_metadata().await;
    }

    db::transaction(async move |tx| {
        let active = tx
            .query(
                "SELECT coalesce(nullif(current_setting('app.widget_project_id', true), ''), \
                 nullif(current_setting('app.workspace_id', true), ''), '')",
            )
            .scalar::<String>()
            .await?;
        if active.as_deref() != Some("") {
            return Err(laravel::abort(500));
        }

        let set_project = "SELECT set_config('app.widget_project_id', $1, true)";
        tx.query(set_project)
            .bind(project_id.to_string())
            .scalar::<String>()
            .await?;
        let result = read_public_metadata().await?;
        // Savepoint release does not reset a transaction-local value.
        tx.query(set_project).bind("").scalar::<String>().await?;
        Ok(result)
    })
    .await
}
