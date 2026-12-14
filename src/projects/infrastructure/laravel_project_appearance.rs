use laravel::model::update;

use crate::feedback::infrastructure::postgres_workspace;
use crate::models::Project;
use crate::projects::application::change_appearance::{AppearanceWrite, ProjectAppearanceStore};
use crate::projects::domain::appearance::{AppearanceIssue, ValidatedAppearance};

pub(crate) struct LaravelProjectAppearance {
    pub(crate) workspace_id: u64,
}

impl ProjectAppearanceStore for LaravelProjectAppearance {
    type Error = laravel::Error;

    async fn save(
        &self,
        project_id: u64,
        appearance: Result<ValidatedAppearance, Vec<AppearanceIssue>>,
    ) -> laravel::Result<AppearanceWrite> {
        postgres_workspace::transaction(self.workspace_id, async move || {
            let mut project =
                Project::first_where(Project::id.eq(project_id) & Project::workspace_id.eq(Some(self.workspace_id)))
                    .await?
                    .ok_or_else(|| laravel::abort(404))?;
            let appearance = match appearance {
                Ok(appearance) => appearance.into_appearance(),
                Err(issues) => return Ok(AppearanceWrite::Invalid(issues)),
            };
            let panel_width = Some(appearance.panel_width);
            update!(project {
                button_label_en: &appearance.button_label_en,
                button_label_es: &appearance.button_label_es,
                button_background_color: &appearance.button_background_color,
                button_text_color: &appearance.button_text_color,
                button_radius: &appearance.button_radius,
                button_position: &appearance.button_position,
                panel_background_color: &appearance.panel_background_color,
                panel_text_color: &appearance.panel_text_color,
                panel_accent_color: &appearance.panel_accent_color,
                panel_width: &panel_width,
            })
            .await?;
            Ok(AppearanceWrite::Saved(project.id))
        })
        .await
    }
}
