use crate::projects::domain::appearance::{AppearanceIssue, ValidatedAppearance, WidgetAppearance};

pub(crate) enum AppearanceWrite {
    Saved(u64),
    Invalid(Vec<AppearanceIssue>),
}

pub(crate) trait ProjectAppearanceStore {
    type Error;

    /// Resolve the workspace-bound project before returning a validation outcome.
    async fn save(
        &self,
        project_id: u64,
        appearance: Result<ValidatedAppearance, Vec<AppearanceIssue>>,
    ) -> Result<AppearanceWrite, Self::Error>;
}

pub(crate) async fn save_widget_appearance<S: ProjectAppearanceStore>(
    store: &S,
    project_id: u64,
    appearance: WidgetAppearance,
) -> Result<AppearanceWrite, S::Error> {
    store.save(project_id, appearance.validate()).await
}
