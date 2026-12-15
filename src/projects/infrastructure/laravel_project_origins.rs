use laravel::model::create;

use crate::feedback::infrastructure::postgres_workspace;
use crate::models::{Project, ProjectOrigin};
use crate::projects::application::manage_origins::{OriginWrite, ProjectOriginStore};
use crate::projects::domain::origin::{ExactOrigin, InvalidOrigin};

pub(crate) struct LaravelProjectOrigins {
    pub(crate) workspace_id: u64,
}

impl LaravelProjectOrigins {
    async fn project(&self, id: u64) -> laravel::Result<Project> {
        Project::first_where(Project::id.eq(id) & Project::workspace_id.eq(Some(self.workspace_id)))
            .await?
            .ok_or_else(|| laravel::abort(404))
    }
}

impl ProjectOriginStore for LaravelProjectOrigins {
    type Error = laravel::Error;

    async fn create(&self, name: &str, origin: ExactOrigin<'_>) -> laravel::Result<u64> {
        let workspace_id = self.workspace_id;
        postgres_workspace::transaction_with_attempts(3, workspace_id, async move || {
            let project = create!(Project {
                name,
                workspace_id: Some(workspace_id),
            })
            .await?;
            create!(ProjectOrigin {
                project_id: project.id,
                workspace_id: Some(workspace_id),
                origin: origin.as_str(),
            })
            .await?;
            Ok(project.id)
        })
        .await
    }

    async fn allow(
        &self,
        project_id: u64,
        origin: Result<ExactOrigin<'_>, InvalidOrigin>,
    ) -> laravel::Result<OriginWrite> {
        postgres_workspace::transaction(self.workspace_id, async || {
            let project = self.project(project_id).await?;
            let Ok(origin) = origin else {
                return Ok(OriginWrite::InvalidOrigin);
            };
            let existing = ProjectOrigin::first_where(
                ProjectOrigin::project_id.eq(project.id) & ProjectOrigin::origin.eq(origin.as_str()),
            )
            .await?;
            if existing.is_none() {
                create!(ProjectOrigin {
                    project_id: project.id,
                    workspace_id: Some(self.workspace_id),
                    origin: origin.as_str(),
                })
                .await?;
            }
            Ok(OriginWrite::Applied(project.id))
        })
        .await
    }

    async fn revoke(&self, project_id: u64, origin_id: u64) -> laravel::Result<u64> {
        postgres_workspace::transaction(self.workspace_id, async || {
            let project = self.project(project_id).await?;
            let origin =
                ProjectOrigin::first_where(ProjectOrigin::id.eq(origin_id) & ProjectOrigin::project_id.eq(project.id))
                    .await?
                    .ok_or_else(|| laravel::abort(404))?;
            origin.delete().await?;
            Ok(project.id)
        })
        .await
    }
}
