use laravel::db::{self, values};
use laravel::model::{create, update};
use laravel::time::Timestamp;

use crate::feedback::application::change_status::FeedbackStatusStore;
use crate::feedback::domain::status::FeedbackStatus;
use crate::jobs::SendWebhookDelivery;
use crate::models::{Feedback, FeedbackStatusEvent, Project};
use crate::webhooks::laravel_adapter::active_project_webhook_id;

use super::postgres_workspace;

pub(crate) struct LaravelFeedbackStatus {
    pub(crate) workspace_id: u64,
    pub(crate) project_id: u64,
    pub(crate) feedback_id: u64,
}

impl FeedbackStatusStore for LaravelFeedbackStatus {
    type Error = laravel::Error;

    async fn change(&self, desired: FeedbackStatus) -> laravel::Result<()> {
        let delivery_job = postgres_workspace::transaction_with_attempts(3, self.workspace_id, async || {
            let project = Project::first_where(
                Project::id.eq(self.project_id) & Project::workspace_id.eq(Some(self.workspace_id)),
            )
            .await?
            .ok_or_else(|| laravel::abort(404))?;
            let workspace_id = self.workspace_id;
            let mut feedback = Feedback::query()
                .filter(Feedback::id.eq(self.feedback_id) & Feedback::project_id.eq(project.id))
                .lock_for_update()
                .first()
                .await?
                .ok_or_else(|| laravel::abort(404))?;

            if desired.changes(&feedback.status) {
                let previous_status = feedback.status.clone();
                update!(feedback {
                    status: desired.as_str()
                })
                .await?;
                create!(FeedbackStatusEvent {
                    feedback_id: feedback.id,
                    workspace_id: Some(workspace_id),
                    previous_status: &previous_status,
                    new_status: desired.as_str(),
                })
                .await?;
                if let Some(project_webhook_id) = active_project_webhook_id(project.id, workspace_id).await? {
                    let now = laravel::now();
                    let delivery_id = db::table("webhook_deliveries")
                        .insert_get_id(
                            values! {
                                workspace_id: workspace_id,
                                project_webhook_id: project_webhook_id,
                                project_id: project.id,
                                feedback_id: feedback.id,
                                event_type: "feedback.status_changed",
                                category: feedback.category,
                                previous_status: Some(previous_status.as_str()),
                                status: desired.as_str(),
                                delivery_status: "queued",
                                attempts: 0,
                                failure_detail: None::<String>,
                                delivery_started_at: None::<Timestamp>,
                                delivered_at: None::<Timestamp>,
                                created_at: now.clone(),
                                updated_at: now,
                            },
                            "id",
                        )
                        .await?;
                    let webhook_delivery_id = u64::try_from(delivery_id).map_err(|_| laravel::abort(500))?;
                    return Ok(Some(SendWebhookDelivery::new(webhook_delivery_id, workspace_id)));
                }
            }

            Ok(None)
        })
        .await?;
        if let Some(job) = delivery_job {
            job.dispatch_recoverably().await;
        }

        Ok(())
    }
}
