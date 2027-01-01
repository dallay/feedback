use crate::projects::domain::trackers::{ProjectTrackers, TrackerIssue, ValidatedProjectTrackers};

pub(crate) enum TrackersWrite {
    Saved(u64),
    Invalid(Vec<TrackerIssue>),
}

pub(crate) trait ProjectTrackersStore {
    type Error;

    /// Resolve the workspace-bound project before returning a validation outcome.
    async fn save(
        &self,
        project_id: u64,
        trackers: Result<ValidatedProjectTrackers, Vec<TrackerIssue>>,
    ) -> Result<TrackersWrite, Self::Error>;
}

pub(crate) async fn save_project_trackers<S: ProjectTrackersStore>(
    store: &S,
    project_id: u64,
    trackers: ProjectTrackers,
) -> Result<TrackersWrite, S::Error> {
    store.save(project_id, trackers.validate()).await
}
