use laravel::db::{self, col, values};

/// The only workspace provisioned by this release. Later onboarding creates separate workspaces.
pub(crate) async fn legacy_workspace_id() -> laravel::Result<u64> {
    db::table("workspaces")
        .filter(col("slug").eq("legacy"))
        .value("id")
        .await?
        .ok_or_else(|| laravel::abort(500))
}

/// Bind the first account to the legacy workspace within the caller's transaction.
pub(crate) async fn grant_legacy_owner(user_id: u64) -> laravel::Result<()> {
    let workspace_id = legacy_workspace_id().await?;
    db::table("workspace_memberships")
        .insert(values! { workspace_id: workspace_id, user_id: user_id, role: "owner" })
        .await?;
    Ok(())
}
