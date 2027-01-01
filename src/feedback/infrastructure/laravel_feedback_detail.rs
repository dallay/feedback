use laravel::db::{self, FromRow, col};
use laravel::time::Timestamp;
use serde::Serialize;

use super::postgres_workspace;
use crate::feedback::application::feedback_detail::{FeedbackDetailReader, FeedbackDetailSnapshot, ReplyPreview};
use crate::feedback::domain::reproduction_context::ReproductionContext;
use crate::models::{Feedback, FeedbackNote, FeedbackReply, FeedbackStatusEvent, Project};

pub(crate) struct LaravelFeedbackDetail {
    pub(crate) workspace_id: u64,
    pub(crate) project_id: u64,
}

#[derive(FromRow, Serialize)]
pub(crate) struct RelatedFeedback {
    id: u64,
    message: String,
    status: String,
    created_at: Timestamp,
}

#[derive(FromRow)]
struct FeedbackAttachmentRow {
    id: u64,
    mime_type: String,
    byte_size: i64,
    width: i32,
    height: i32,
    created_at: Timestamp,
    deleted_at: Option<Timestamp>,
}

#[derive(Serialize)]
pub(crate) struct FeedbackAttachmentSummary {
    id: u64,
    mime_type: String,
    byte_size: i64,
    width: i32,
    height: i32,
    created_at: Timestamp,
    pending_deletion: bool,
}

#[derive(Serialize)]
pub(crate) struct ProjectTrackerDefaults {
    pub(crate) github_repository: Option<String>,
    pub(crate) linear_workspace: Option<String>,
    pub(crate) linear_team_key: Option<String>,
}

/// Private page projection. Related reports expose only their summary, not their contact or notes.
pub(crate) struct LaravelFeedbackSnapshot {
    pub(crate) project_name: String,
    pub(crate) project_trackers: ProjectTrackerDefaults,
    pub(crate) feedback: Feedback,
    pub(crate) reproduction_context: Option<ReproductionContext>,
    pub(crate) attachment: Option<FeedbackAttachmentSummary>,
    pub(crate) canonical_feedback_id: u64,
    pub(crate) related_feedback: Vec<RelatedFeedback>,
    pub(crate) notes: Vec<FeedbackNote>,
    pub(crate) status_events: Vec<FeedbackStatusEvent>,
    pub(crate) replies: Vec<FeedbackReply>,
}

impl FeedbackDetailSnapshot for LaravelFeedbackSnapshot {
    fn related_count(&self) -> usize {
        self.related_feedback.len()
    }

    fn reply_preview(&self) -> ReplyPreview<'_> {
        ReplyPreview {
            recipient: self.feedback.email.as_deref(),
            consent: self.feedback.reply_consent_at.is_some(),
        }
    }
}

impl FeedbackDetailReader for LaravelFeedbackDetail {
    type Snapshot = LaravelFeedbackSnapshot;
    type Error = laravel::Error;

    async fn read(&self, feedback_id: u64) -> laravel::Result<Self::Snapshot> {
        postgres_workspace::transaction(self.workspace_id, async move || {
            let project = Project::first_where(
                Project::id.eq(self.project_id) & Project::workspace_id.eq(Some(self.workspace_id)),
            )
            .await?
            .ok_or_else(|| laravel::abort(404))?;
            let feedback = feedback_in_project(self.project_id, feedback_id).await?;
            let canonical_feedback_id = feedback.canonical_feedback_id.unwrap_or(feedback.id);
            let canonical_feedback = feedback_in_project(self.project_id, canonical_feedback_id).await?;
            if canonical_feedback.canonical_feedback_id.is_some() {
                return Err(laravel::abort(409));
            }
            let related_feedback = db::table("feedbacks")
                .select(["id", "message", "status", "created_at"])
                .filter(col("project_id").eq(self.project_id))
                .filter(col("canonical_feedback_id").eq(canonical_feedback_id))
                .order_by(col("created_at").asc())
                .order_by(col("id").asc())
                .get::<RelatedFeedback>()
                .await?;
            let notes = FeedbackNote::query()
                .filter(FeedbackNote::feedback_id.eq(feedback.id))
                .order_by(FeedbackNote::created_at.asc())
                .order_by(FeedbackNote::id.asc())
                .get()
                .await?;
            let status_events = FeedbackStatusEvent::query()
                .filter(FeedbackStatusEvent::feedback_id.eq(feedback.id))
                .order_by(FeedbackStatusEvent::created_at.asc())
                .order_by(FeedbackStatusEvent::id.asc())
                .get()
                .await?;
            let replies = FeedbackReply::query()
                .filter(FeedbackReply::feedback_id.eq(feedback.id))
                .order_by(FeedbackReply::created_at.desc())
                .order_by(FeedbackReply::id.desc())
                .get()
                .await?;
            let now = laravel::now().timestamp();
            let attachment = db::table("feedback_attachments")
                .select([
                    "id",
                    "mime_type",
                    "byte_size",
                    "width",
                    "height",
                    "created_at",
                    "deleted_at",
                ])
                .filter(
                    col("feedback_id").eq(feedback.id)
                        & col("project_id").eq(self.project_id)
                        & col("workspace_id").eq(self.workspace_id)
                        & ((col("deleted_at").is_null() & col("expires_at").gt(now)) | col("deleted_at").is_not_null()),
                )
                .first::<FeedbackAttachmentRow>()
                .await?
                .map(|row| FeedbackAttachmentSummary {
                    id: row.id,
                    mime_type: row.mime_type,
                    byte_size: row.byte_size,
                    width: row.width,
                    height: row.height,
                    created_at: row.created_at,
                    pending_deletion: row.deleted_at.is_some(),
                });
            Ok(LaravelFeedbackSnapshot {
                project_name: project.name,
                project_trackers: ProjectTrackerDefaults {
                    github_repository: project.github_repository,
                    linear_workspace: project.linear_workspace,
                    linear_team_key: project.linear_team_key,
                },
                reproduction_context: feedback.reproduction_context(),
                attachment,
                feedback,
                canonical_feedback_id,
                related_feedback,
                notes,
                status_events,
                replies,
            })
        })
        .await
    }
}

async fn feedback_in_project(project_id: u64, feedback_id: u64) -> laravel::Result<Feedback> {
    Feedback::first_where(Feedback::id.eq(feedback_id) & Feedback::project_id.eq(project_id))
        .await?
        .ok_or_else(|| laravel::abort(404))
}
