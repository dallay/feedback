use laravel::db::{self, Builder, FromRow, col};

use crate::models::Project;

#[derive(FromRow)]
pub(super) struct PrivateWorkspace {
    id: u64,
    role: String,
}

impl PrivateWorkspace {
    /// Legacy URLs have no workspace segment. Resolve only a sole membership; never pick a tenant
    /// on the user's behalf. An explicit workspace picker will be added before team onboarding.
    pub(super) async fn for_user(user_id: u64) -> laravel::Result<Self> {
        let memberships = db::table("workspace_memberships")
            .select([col("workspace_id").alias("id"), col("role").alias("role")])
            .filter(col("user_id").eq(user_id))
            .limit(2)
            .get::<Self>()
            .await?;
        let mut memberships = memberships.into_iter();
        match (memberships.next(), memberships.next()) {
            (Some(workspace), None) => Ok(workspace),
            _ => Err(laravel::abort(404)),
        }
    }

    pub(super) fn owner_workspace_id(&self) -> laravel::Result<u64> {
        if self.role == "owner" {
            Ok(self.id)
        } else {
            Err(laravel::abort(404))
        }
    }

    pub(super) fn project_ids(&self) -> Builder {
        db::table("projects")
            .select(["id"])
            .filter(col("workspace_id").eq(self.id))
    }

    pub(super) async fn project(&self, project_id: u64) -> laravel::Result<Project> {
        Project::first_where(Project::id.eq(project_id) & Project::workspace_id.eq(Some(self.id)))
            .await?
            .ok_or_else(|| laravel::abort(404))
    }
}
