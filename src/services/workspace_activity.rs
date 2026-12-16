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
