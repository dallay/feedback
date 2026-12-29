use laravel::db::{self, Builder, Driver, FromRow, col};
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

    /// Recheck the authorized mapping inside the write transaction with a shared lock.
    ///
    /// On PostgreSQL this uses `FOR KEY SHARE` across `project_origins`, `projects`, and
    /// `workspaces` so concurrent feedback writes and presence updates run in parallel without
    /// deadlocking on `project_origins.last_seen_at`, while workspace archival (`FOR UPDATE`)
    /// still waits for in-flight transactions before setting `archived_at`.
    pub(crate) async fn lock(&self, origin: &str) -> laravel::Result<()> {
        let matched = if db::default_connection()?.driver() == Driver::Postgres {
            db::default_connection()?
                .query(
                    "SELECT projects.workspace_id AS workspace_id, \
                            projects.id AS project_id, \
                            project_origins.id AS origin_id \
                     FROM project_origins \
                     INNER JOIN projects ON project_origins.project_id = projects.id \
                     INNER JOIN workspaces ON projects.workspace_id = workspaces.id \
                     WHERE workspaces.archived_at IS NULL \
                       AND projects.id = $1 \
                       AND projects.workspace_id = $2 \
                       AND project_origins.id = $3 \
                       AND project_origins.origin = $4 \
                     LIMIT 1 \
                     FOR KEY SHARE",
                )
                .use_write_connection()
                .bind(self.project_id)
                .bind(self.workspace_id)
                .bind(self.origin_id)
                .bind(origin)
                .select_one_as::<Self>()
                .await?
        } else {
            Self::query()
                .filter(col("projects.id").eq(self.project_id))
                .filter(col("projects.workspace_id").eq(self.workspace_id))
                .filter(col("project_origins.id").eq(self.origin_id))
                .filter(col("project_origins.origin").eq(origin))
                .shared_lock()
                .first::<Self>()
                .await?
        };
        matched.ok_or_else(|| laravel::abort(403))?;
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

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use laravel::db::{self, Driver, col, values};
    use tokio::sync::Barrier;

    use crate::feedback::infrastructure::postgres_workspace;

    use super::WidgetScope;

    #[tokio::test]
    async fn widget_scope_lock_allows_concurrent_shared_locks_on_postgres() -> laravel::Result<()> {
        let app = crate::configure()
            .for_testing(env!("CARGO_MANIFEST_DIR"))
            .with_envs([("APP_ENV", "testing"), ("OTEL_SDK_DISABLED", "true")])
            .create();
        let is_postgres = app
            .scope(async || Ok::<_, laravel::Error>(db::default_connection()?.driver() == Driver::Postgres))
            .await?;
        if !is_postgres {
            return Ok(());
        }
        crate::services::ensure_postgres_migrated(&app).await;

        let slug = format!("scope-lock-shared-{}", std::process::id());
        let origin = "https://shared-lock.example";
        let scope = app
            .scope(async || {
                let workspace_id = u64::try_from(
                    db::table("workspaces")
                        .insert_get_id(values! { name: "Scope Lock", slug: &slug }, "id")
                        .await?,
                )
                .map_err(|_| laravel::abort(500))?;
                let project_id = u64::try_from(
                    db::table("projects")
                        .insert_get_id(values! { name: "Scope Lock Project", workspace_id: workspace_id }, "id")
                        .await?,
                )
                .map_err(|_| laravel::abort(500))?;
                let origin_id = u64::try_from(
                    db::table("project_origins")
                        .insert_get_id(
                            values! { project_id: project_id, workspace_id: workspace_id, origin: origin },
                            "id",
                        )
                        .await?,
                )
                .map_err(|_| laravel::abort(500))?;
                Ok::<_, laravel::Error>(WidgetScope {
                    workspace_id,
                    project_id,
                    origin_id,
                })
            })
            .await?;

        let barrier = Arc::new(Barrier::new(2));
        let mut handles = Vec::new();
        for _ in 0..2 {
            let task_app = app.clone();
            let task_scope = scope.clone();
            let task_barrier = Arc::clone(&barrier);
            handles.push(tokio::spawn(async move {
                task_app
                    .scope(async || {
                        postgres_workspace::transaction(task_scope.workspace_id, async || {
                            task_scope.lock(origin).await?;
                            task_barrier.wait().await;
                            Ok(())
                        })
                        .await
                    })
                    .await
            }));
        }

        for handle in handles {
            tokio::time::timeout(Duration::from_secs(5), handle)
                .await
                .map_err(|_| laravel::abort(500))?
                .map_err(|_| laravel::abort(500))??;
        }

        app.scope(async || {
            db::table("projects")
                .filter(col("workspace_id").eq(scope.workspace_id))
                .delete()
                .await?;
            db::table("workspaces")
                .filter(col("id").eq(scope.workspace_id))
                .delete()
                .await?;
            Ok(())
        })
        .await
    }
}
