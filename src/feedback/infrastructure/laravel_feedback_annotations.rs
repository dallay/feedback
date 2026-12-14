use laravel::model::{create, update};

use crate::feedback::application::annotate_feedback::FeedbackAnnotationStore;
use crate::feedback::domain::annotation::{Annotation, AnnotationDraft, InvalidAnnotation};
use crate::models::{Feedback, FeedbackNote, Project};

use super::postgres_workspace;

pub(crate) struct LaravelFeedbackAnnotations {
    pub(crate) workspace_id: u64,
    pub(crate) project_id: u64,
    pub(crate) feedback_id: u64,
}

impl FeedbackAnnotationStore for LaravelFeedbackAnnotations {
    type Error = laravel::Error;

    async fn apply(&self, draft: AnnotationDraft) -> laravel::Result<()> {
        postgres_workspace::transaction(self.workspace_id, async move || {
            let project = Project::first_where(
                Project::id.eq(self.project_id) & Project::workspace_id.eq(Some(self.workspace_id)),
            )
            .await?
            .ok_or_else(|| laravel::abort(404))?;
            let mut feedback = Feedback::first_where(Feedback::id.eq(self.feedback_id) & Feedback::project_id.eq(project.id))
                .await?
                .ok_or_else(|| laravel::abort(404))?;

            match draft.validate() {
                Ok(Annotation::PrivateNote(body)) => {
                    create!(FeedbackNote {
                        feedback_id: feedback.id,
                        workspace_id: Some(self.workspace_id),
                        body,
                    })
                    .await?;
                }
                Ok(Annotation::IssueLink(link)) => {
                    update!(feedback {
                        external_issue_url: link
                    })
                    .await?;
                }
                Err(InvalidAnnotation::EmptyNote) => {
                    laravel::validation::invalid!(body => "Enter a private note.");
                }
                Err(InvalidAnnotation::InvalidIssueUrl) => {
                    laravel::validation::invalid!(external_issue_url => "Enter a valid HTTPS GitHub or Linear issue URL.");
                }
            }

            Ok(())
        })
        .await
    }
}
