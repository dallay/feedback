use laravel::db::{self, FromRow, col};
use laravel::model::update;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::feedback::application::group_duplicates::{DuplicateStore, parse_candidate_id};
use crate::feedback::domain::duplicate::{DuplicateAction, DuplicateEdit};
use crate::models::{Feedback, Project};

use super::postgres_workspace;

const MAX_DUPLICATE_CANDIDATES: u64 = 20;

#[derive(FromRow, Serialize)]
pub(crate) struct DuplicateCandidate {
    id: u64,
    message: String,
    status: String,
    created_at: Timestamp,
}

pub(crate) struct LaravelDuplicateStore {
    pub(crate) workspace_id: u64,
    pub(crate) project_id: u64,
}

impl DuplicateStore for LaravelDuplicateStore {
    type Candidate = DuplicateCandidate;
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

    async fn candidates(&self, canonical_id: u64, query: Option<&str>) -> laravel::Result<Vec<DuplicateCandidate>> {
        postgres_workspace::transaction(self.workspace_id, async || {
            Project::first_where(Project::id.eq(self.project_id) & Project::workspace_id.eq(Some(self.workspace_id)))
                .await?
                .ok_or_else(|| laravel::abort(404))?;
            let open_report = Feedback::first_where(
                Feedback::id.eq(canonical_id)
                    & Feedback::project_id.eq(self.project_id)
                    & Feedback::workspace_id.eq(Some(self.workspace_id)),
            )
            .await?
            .ok_or_else(|| laravel::abort(404))?;
            if open_report.canonical_feedback_id.is_some() {
                return Ok(Vec::new());
            }

            self.candidates_query(canonical_id, query)
                .get::<DuplicateCandidate>()
                .await
        })
        .await
    }
}

impl LaravelDuplicateStore {
    pub(crate) fn candidates_query(&self, canonical_id: u64, query: Option<&str>) -> db::Builder {
        let linked_duplicates = db::table("feedbacks as dup")
            .select(["dup.id"])
            .filter(col("dup.project_id").eq(self.project_id))
            .filter(col("dup.workspace_id").eq(self.workspace_id))
            .filter(col("dup.canonical_feedback_id").eq(col("feedbacks.id")));

        let mut candidates = db::table("feedbacks")
            .select(["id", "message", "status", "created_at"])
            .filter(col("project_id").eq(self.project_id))
            .filter(col("workspace_id").eq(self.workspace_id))
            .filter(col("id").ne(canonical_id))
            .filter(col("canonical_feedback_id").is_null())
            .filter(!db::exists(linked_duplicates));

        if let Some(search) = query {
            if let Some(exact_id) = parse_candidate_id(search) {
                candidates = candidates.filter(col("id").eq(exact_id) | col("message").contains(search));
            } else {
                candidates = candidates.filter(col("message").contains(search));
            }
        }

        candidates
            .order_by(col("created_at").desc())
            .order_by(col("id").desc())
            .limit(MAX_DUPLICATE_CANDIDATES)
    }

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
