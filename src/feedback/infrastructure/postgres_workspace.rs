use laravel::db::{self, Driver, Transaction};

const CURRENT_WORKSPACE: &str = "SELECT coalesce(current_setting('app.workspace_id', true), '')";
const SET_LOCAL_WORKSPACE: &str = "SELECT set_config('app.workspace_id', $1, true)";

/// Run a database-only operation using a workspace resolved by a trusted server adapter.
///
/// Models use the same connection pinned by Laravel's transaction. Restore the previous value
/// on success because releasing a savepoint does not reset transaction-local settings. On error
/// Laravel rolls back the transaction or savepoint. Never switch tenants inside a scoped operation.
pub(crate) async fn transaction<T>(
    workspace_id: u64,
    operation: impl AsyncFnOnce() -> laravel::Result<T>,
) -> laravel::Result<T> {
    db::transaction(async move |tx| with_workspace(tx, workspace_id, operation).await).await
}

/// Bind the workspace from scratch on each database retry, not before opening the transaction.
pub(crate) async fn transaction_with_attempts<T>(
    attempts: u32,
    workspace_id: u64,
    operation: impl AsyncFnOnce() -> laravel::Result<T> + Clone,
) -> laravel::Result<T> {
    db::transaction_with_attempts(attempts, async move |tx| {
        with_workspace(tx, workspace_id, operation).await
    })
    .await
}

async fn with_workspace<T>(
    tx: &mut Transaction<'_>,
    workspace_id: u64,
    operation: impl AsyncFnOnce() -> laravel::Result<T>,
) -> laravel::Result<T> {
    if tx.driver() != Driver::Postgres {
        return operation().await;
    }

    let workspace = workspace_id.to_string();
    let previous = tx
        .query(CURRENT_WORKSPACE)
        .scalar::<String>()
        .await?
        .ok_or_else(|| laravel::abort(500))?;
    if !previous.is_empty() && previous != workspace {
        return Err(laravel::abort(500));
    }

    set_local_workspace(tx, &workspace).await?;
    let result = operation().await?;
    set_local_workspace(tx, &previous).await?;
    Ok(result)
}

async fn set_local_workspace(tx: &mut Transaction<'_>, value: &str) -> laravel::Result<()> {
    tx.query(SET_LOCAL_WORKSPACE).bind(value).scalar::<String>().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[laravel::test(app = crate::testing::create)]
    async fn nested_scope_cannot_switch_workspaces_or_clear_the_outer_scope() -> laravel::Result<()> {
        if db::default_connection()?.driver() != Driver::Postgres {
            return Ok(());
        }

        transaction(41, async || {
            transaction(41, async || Ok(())).await?;
            let result = transaction(42, async || -> laravel::Result<()> {
                panic!("a different workspace must be rejected before the callback")
            })
            .await;
            assert!(result.is_err());

            let active = db::default_connection()?
                .query(CURRENT_WORKSPACE)
                .scalar::<String>()
                .await?;
            assert_eq!(active.as_deref(), Some("41"));
            Ok(())
        })
        .await?;
        let active = db::default_connection()?
            .query(CURRENT_WORKSPACE)
            .scalar::<String>()
            .await?;
        assert_eq!(active.as_deref(), Some(""));
        Ok(())
    }
}
