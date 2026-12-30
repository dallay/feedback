use laravel::db::{self, Builder, col};

fn active_workspaces() -> Builder {
    db::table("workspaces")
        .select([col("id")])
        .filter(col("archived_at").is_null())
}

/// A read-only check immediately before a provider call; it cannot cancel an in-flight call.
pub(crate) async fn is_active(workspace_id: u64) -> laravel::Result<bool> {
    active_workspaces().filter(col("id").eq(workspace_id)).exists().await
}

/// Serialize a new scoped mutation or claim against closing the workspace.
pub(crate) async fn lock_active(workspace_id: u64) -> laravel::Result<bool> {
    Ok(active_workspaces()
        .filter(col("id").eq(workspace_id))
        .lock_for_update()
        .value::<u64>("id")
        .await?
        .is_some())
}

/// Hold a shared row lock on an active workspace so concurrent scoped writes or
/// webhook claims run in parallel while workspace archival waits for in-flight work.
/// On SQLite, `shared_lock()` omits the row-lock clause and performs a non-locking active check.
pub(crate) async fn lock_active_shared(workspace_id: u64) -> laravel::Result<bool> {
    Ok(active_workspaces()
        .filter(col("id").eq(workspace_id))
        .shared_lock()
        .value::<u64>("id")
        .await?
        .is_some())
}

pub(crate) async fn invitation_workspace_is_active(invitation_id: u64) -> laravel::Result<bool> {
    db::table("workspace_invitations")
        .join(
            "workspaces",
            col("workspace_invitations.workspace_id").eq(col("workspaces.id")),
        )
        .filter(col("workspace_invitations.id").eq(invitation_id))
        .filter(col("workspace_invitations.revoked_at").is_null())
        .filter(col("workspaces.archived_at").is_null())
        .exists()
        .await
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use laravel::db::{self, Driver, col, values};
    use tokio::sync::Barrier;

    use super::lock_active_shared;

    #[tokio::test]
    async fn lock_active_shared_allows_concurrent_transactions_on_postgres() -> laravel::Result<()> {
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

        let slug = format!("shared-activity-lock-{}", std::process::id());
        let workspace_id = app
            .scope(async || {
                u64::try_from(
                    db::table("workspaces")
                        .insert_get_id(values! { name: "Shared Activity", slug: &slug }, "id")
                        .await?,
                )
                .map_err(|_| laravel::abort(500))
            })
            .await?;
        let barrier = Arc::new(Barrier::new(2));

        let mut handles = Vec::new();
        for _ in 0..2 {
            let task_app = app.clone();
            let task_barrier = Arc::clone(&barrier);
            handles.push(tokio::spawn(async move {
                task_app
                    .scope(async || {
                        db::transaction(async move |_| {
                            assert!(lock_active_shared(workspace_id).await?);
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
            db::table("workspaces")
                .filter(col("id").eq(workspace_id))
                .delete()
                .await?;
            Ok(())
        })
        .await
    }
}
