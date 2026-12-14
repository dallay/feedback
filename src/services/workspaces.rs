use crate::workspace_provisioning::{
    application::{Creation, WorkspaceProvisioningStore},
    domain::WorkspaceDraft,
};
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

pub(crate) struct LaravelWorkspaceProvisioning;

impl WorkspaceProvisioningStore for LaravelWorkspaceProvisioning {
    type Error = laravel::Error;

    async fn create_with_owner(&self, draft: &WorkspaceDraft<'_>, owner_id: u64) -> laravel::Result<Creation> {
        db::transaction(async |_| {
            let now = laravel::now().timestamp();
            let inserted = db::table("workspaces")
                .insert_or_ignore(values! { name: draft.name, slug: draft.slug, created_at: now, updated_at: now })
                .await?;
            if inserted != 1 {
                return Ok(Creation::SlugTaken);
            }
            let workspace_id = db::table("workspaces")
                .filter(col("slug").eq(draft.slug))
                .value::<u64>("id")
                .await?
                .ok_or_else(|| laravel::abort(500))?;
            db::table("workspace_memberships")
                .insert(values! {
                    workspace_id: workspace_id,
                    user_id: owner_id,
                    role: "owner",
                    created_at: now,
                    updated_at: now,
                })
                .await?;
            Ok(Creation::Created)
        })
        .await
    }
}
