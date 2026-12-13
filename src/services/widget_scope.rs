use laravel::db::{self, Builder, FromRow, col};
use laravel::http::Request;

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
            .filter(col("projects.workspace_id").is_not_null())
            .select([
                col("projects.workspace_id").alias("workspace_id"),
                col("projects.id").alias("project_id"),
                col("project_origins.id").alias("origin_id"),
            ])
    }

    pub(crate) async fn resolve(project_id: u64, origin: &str) -> laravel::Result<Option<Self>> {
        Self::query()
            .filter(col("projects.id").eq(project_id))
            .filter(col("project_origins.origin").eq(origin))
            .first()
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
