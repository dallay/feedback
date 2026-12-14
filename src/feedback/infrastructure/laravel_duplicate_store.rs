use laravel::model::update;

use crate::feedback::application::group_duplicates::DuplicateStore;
use crate::feedback::domain::duplicate::{DuplicateAction, DuplicateEdit};
use crate::models::{Feedback, Project};

use super::postgres_workspace;

pub(crate) struct LaravelDuplicateStore {
    pub(crate) workspace_id: u64,
    pub(crate) project_id: u64,
}

impl DuplicateStore for LaravelDuplicateStore {
    type Error = laravel::Error;

    async fn apply(&self, edit: DuplicateEdit) -> laravel::Result<()> {
        postgres_workspace::transaction_with_attempts(3, self.workspace_id, async || {
            // Serialize group topology within the project before locking either report.
            Project::query()
                .filter(Project::id.eq(self.project_id) & Project::workspace_id.eq(Some(self.workspace_id)))
                .lock_for_update()
                .first()
                .await?
                .ok_or_else(|| laravel::abort(404))?;
            let canonical = self.lock_report(edit.canonical_id).await?;
            if edit.is_self_group() {
                return Err(laravel::abort(409));
            }
            let mut related = self.lock_report(edit.related_id).await?;
            if !edit.allows_current_parents(canonical.canonical_feedback_id, related.canonical_feedback_id) {
                return Err(laravel::abort(409));
            }
            if edit.action == DuplicateAction::Group
                && Feedback::query()
                    .filter(
                        Feedback::project_id.eq(self.project_id) & Feedback::canonical_feedback_id.eq(Some(related.id)),
                    )
                    .count()
                    .await?
                    > 0
            {
                return Err(laravel::abort(409));
            }

            update!(related {
                canonical_feedback_id: edit.new_parent()
            })
            .await?;
            Ok(())
        })
        .await
    }
}

impl LaravelDuplicateStore {
    async fn lock_report(&self, feedback_id: u64) -> laravel::Result<Feedback> {
        Feedback::query()
            .filter(
                Feedback::project_id.eq(self.project_id)
                    & Feedback::workspace_id.eq(Some(self.workspace_id))
                    & Feedback::id.eq(feedback_id),
            )
            .lock_for_update()
            .first()
            .await?
            .ok_or_else(|| laravel::abort(404))
    }
}
