use laravel::db::{self, col};
use laravel::model::update;

use crate::feedback::application::widget_configuration::{
    WidgetAppearance, WidgetConfiguration, WidgetConfigurationReader, WidgetPresenceStore,
};
use crate::models::{Project, ProjectOrigin};
use crate::services::widget_scope::{WidgetScope, with_public_project};

use super::postgres_workspace;

pub(crate) struct LaravelWidgetConfiguration;

impl WidgetConfigurationReader for LaravelWidgetConfiguration {
    type Error = laravel::Error;

    async fn read(&self, project_id: u64) -> laravel::Result<WidgetConfiguration> {
        let (project, allowed_origins) = with_public_project(project_id, async || {
            let active = db::table("projects")
                .join("workspaces", col("projects.workspace_id").eq(col("workspaces.id")))
                .select([col("projects.id")])
                .filter(col("projects.id").eq(project_id))
                .filter(col("workspaces.archived_at").is_null())
                .exists()
                .await?;
            if !active {
                return Err(laravel::abort(404));
            }
            let project = Project::first_where(Project::id.eq(project_id) & Project::workspace_id.is_not_null())
                .await?
                .ok_or_else(|| laravel::abort(404))?;
            let origins = ProjectOrigin::query()
                .filter(ProjectOrigin::project_id.eq(project.id))
                .order_by(ProjectOrigin::origin.asc())
                .get()
                .await?;
            Ok((
                project,
                origins.into_iter().map(|origin| origin.origin).collect::<Vec<_>>(),
            ))
        })
        .await?;

        Ok(WidgetConfiguration {
            project_id: project.id,
            allowed_origins,
            appearance: WidgetAppearance {
                button_label_en: project.button_label_en,
                button_label_es: project.button_label_es,
                button_background_color: project.button_background_color,
                button_text_color: project.button_text_color,
                button_radius: project.button_radius,
                button_position: project.button_position,
                panel_background_color: project.panel_background_color,
                panel_text_color: project.panel_text_color,
                panel_accent_color: project.panel_accent_color,
                panel_width: project.panel_width,
            },
        })
    }
}

pub(crate) struct LaravelWidgetPresence<'a> {
    pub(crate) scope: WidgetScope,
    pub(crate) origin: &'a str,
}

impl WidgetPresenceStore for LaravelWidgetPresence<'_> {
    type Error = laravel::Error;

    async fn record(&self) -> laravel::Result<()> {
        postgres_workspace::transaction(self.scope.workspace_id, async || {
            self.scope.lock(self.origin).await?;
            let mut project_origin = ProjectOrigin::find_or_fail(self.scope.origin_id).await?;
            update!(project_origin {
                last_seen_at: laravel::now()
            })
            .await?;
            Ok(())
        })
        .await
    }
}
