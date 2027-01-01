use laravel::model::update;

use crate::feedback::infrastructure::postgres_workspace;
use crate::models::Project;
use crate::projects::application::change_trackers::{ProjectTrackersStore, TrackersWrite};
use crate::projects::domain::trackers::{TrackerIssue, ValidatedProjectTrackers};

pub(crate) struct LaravelProjectTrackers {
    pub(crate) workspace_id: u64,
}

impl ProjectTrackersStore for LaravelProjectTrackers {
    type Error = laravel::Error;

    async fn save(
        &self,
        project_id: u64,
        trackers: Result<ValidatedProjectTrackers, Vec<TrackerIssue>>,
    ) -> laravel::Result<TrackersWrite> {
        postgres_workspace::transaction(self.workspace_id, async move || {
            let mut project =
                Project::first_where(Project::id.eq(project_id) & Project::workspace_id.eq(Some(self.workspace_id)))
                    .await?
                    .ok_or_else(|| laravel::abort(404))?;
            let trackers = match trackers {
                Ok(trackers) => trackers.into_trackers(),
                Err(issues) => return Ok(TrackersWrite::Invalid(issues)),
            };
            update!(project {
                github_repository: &trackers.github_repository,
                linear_workspace: &trackers.linear_workspace,
                linear_team_key: &trackers.linear_team_key,
            })
            .await?;
            Ok(TrackersWrite::Saved(project.id))
        })
        .await
    }
}
