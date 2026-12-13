use laravel::auth::Authenticated;
use laravel::db::{self, Builder, FromRow, col};
use laravel::inertia::{self, Page, props};
use serde::{Deserialize, Serialize};

use crate::feedback::infrastructure::postgres_workspace;
use crate::models::{Project, User};

#[derive(Deserialize)]
pub(crate) struct WorkspaceParams {
    pub(super) workspace: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct ProjectParams {
    pub(super) workspace: Option<String>,
    pub(super) project_id: u64,
}

#[derive(Deserialize)]
pub(crate) struct OriginParams {
    pub(super) workspace: Option<String>,
    pub(super) project_id: u64,
    pub(super) origin_id: u64,
}

#[derive(Deserialize)]
pub(crate) struct FeedbackParams {
    pub(super) workspace: Option<String>,
    pub(super) project_id: u64,
    pub(super) feedback_id: u64,
}

#[derive(Deserialize)]
pub(crate) struct DuplicateFeedbackParams {
    pub(super) workspace: Option<String>,
    pub(super) project_id: u64,
    pub(super) feedback_id: u64,
    pub(super) related_feedback_id: u64,
}

#[derive(FromRow, Serialize)]
pub(super) struct PrivateWorkspace {
    #[serde(skip)]
    id: u64,
    #[serde(skip)]
    role: String,
    slug: String,
    name: String,
}

pub(crate) async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let mut workspaces = PrivateWorkspace::memberships(user.id).get::<PrivateWorkspace>().await?;
    workspaces.retain(|workspace| valid_slug(&workspace.slug));
    let invitation_workspaces = if crate::config::invitations::enabled() {
        workspaces
            .iter()
            .filter(|workspace| workspace.role == "owner")
            .map(|workspace| workspace.slug.as_str())
            .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    Ok(inertia::render(
        "Workspaces/Index",
        props! { workspaces, invitationWorkspaces => invitation_workspaces },
    ))
}

impl PrivateWorkspace {
    fn memberships(user_id: u64) -> Builder {
        db::table("workspace_memberships")
            .join(
                "workspaces",
                col("workspace_memberships.workspace_id").eq(col("workspaces.id")),
            )
            .select([
                col("workspaces.id").alias("id"),
                col("workspace_memberships.role").alias("role"),
                col("workspaces.slug").alias("slug"),
                col("workspaces.name").alias("name"),
            ])
            .filter(col("workspace_memberships.user_id").eq(user_id))
            .order_by(col("workspaces.name").asc())
            .order_by(col("workspaces.slug").asc())
    }

    pub(super) async fn has_multiple(user_id: u64) -> laravel::Result<bool> {
        Ok(Self::memberships(user_id).limit(2).get::<Self>().await?.len() > 1)
    }

    /// The URL identifies a workspace, never grants membership. Legacy URLs are supported only
    /// when a sole membership can be resolved without guessing.
    pub(super) async fn for_request(user_id: u64, slug: Option<&str>) -> laravel::Result<Self> {
        let query = Self::memberships(user_id);
        if let Some(slug) = slug {
            if !valid_slug(slug) {
                return Err(laravel::abort(404));
            }
            return query
                .filter(col("workspaces.slug").eq(slug))
                .first::<Self>()
                .await?
                .ok_or_else(|| laravel::abort(404));
        }

        let mut memberships = query.limit(2).get::<Self>().await?.into_iter();
        match (memberships.next(), memberships.next()) {
            (Some(workspace), None) => Ok(workspace),
            _ => Err(laravel::abort(404)),
        }
    }

    fn base(&self, slug: Option<&str>) -> String {
        if slug.is_some() {
            format!("/w/{}", self.slug)
        } else {
            String::new()
        }
    }

    pub(super) fn share(&self, slug: Option<&str>) -> laravel::Result<()> {
        inertia::share("workspaceBase", self.base(slug))
    }

    pub(super) fn project_url(&self, slug: Option<&str>, project_id: u64) -> String {
        format!("{}/projects/{project_id}", self.base(slug))
    }

    pub(super) fn owner_workspace_id(&self) -> laravel::Result<u64> {
        if self.role == "owner" {
            Ok(self.id)
        } else {
            Err(laravel::abort(404))
        }
    }

    pub(super) fn is_owner(&self) -> bool {
        self.role == "owner"
    }

    /// Run workspace data access on a transaction bound to this verified membership.
    pub(super) async fn transaction<T>(
        &self,
        operation: impl AsyncFnOnce() -> laravel::Result<T>,
    ) -> laravel::Result<T> {
        postgres_workspace::transaction(self.id, operation).await
    }

    pub(super) async fn transaction_with_attempts<T>(
        &self,
        attempts: u32,
        operation: impl AsyncFnOnce() -> laravel::Result<T> + Clone,
    ) -> laravel::Result<T> {
        postgres_workspace::transaction_with_attempts(attempts, self.id, operation).await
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

fn valid_slug(slug: &str) -> bool {
    !slug.is_empty()
        && slug.len() <= 80
        && !slug.starts_with('-')
        && !slug.ends_with('-')
        && slug
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}
