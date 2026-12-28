use laravel::db::{self, values};
use laravel::model::create;

use crate::feedback::application::submit_feedback::FeedbackIntakeStore;
use crate::feedback::domain::submission::ValidatedSubmission;
use crate::jobs::SendWebhookDelivery;
use crate::models::{Feedback, FeedbackAttachment};
use crate::services::widget_scope::WidgetScope;
use crate::webhooks::laravel_adapter::active_project_webhook_id;

use super::attachment_storage;
use super::postgres_workspace;

pub(crate) struct LaravelFeedbackIntake<'a> {
    pub(crate) scope: WidgetScope,
    pub(crate) origin: &'a str,
}

impl FeedbackIntakeStore for LaravelFeedbackIntake<'_> {
    type Error = laravel::Error;

    async fn persist(&self, form: ValidatedSubmission) -> laravel::Result<()> {
        let scope = &self.scope;
        let origin = self.origin;
        let reply_consent_at = if form.reply_consent { Some(laravel::now()) } else { None };
        let reproduction_context = form.reproduction_context;
        let screenshot = form.screenshot;

        let stored_object = match screenshot.as_ref() {
            Some(validated) => {
                Some(attachment_storage::put_screenshot(scope.workspace_id, scope.project_id, validated).await?)
            }
            None => None,
        };

        let tx_result = postgres_workspace::transaction(scope.workspace_id, async || {
            scope.lock(origin).await?;
            let feedback = create!(Feedback {
                project_id: scope.project_id,
                workspace_id: Some(scope.workspace_id),
                message: &form.message,
                category: form.category,
                email: form.email,
                reply_consent_at,
                reproduction_path: reproduction_context
                    .as_ref()
                    .and_then(|context| context.page_path.clone()),
                reproduction_app_version: reproduction_context
                    .as_ref()
                    .and_then(|context| context.app_version.clone()),
                reproduction_viewport_width: reproduction_context
                    .as_ref()
                    .and_then(|context| context.viewport.as_ref())
                    .map(|viewport| i32::from(viewport.width)),
                reproduction_viewport_height: reproduction_context
                    .as_ref()
                    .and_then(|context| context.viewport.as_ref())
                    .map(|viewport| i32::from(viewport.height)),
                status: "new",
            })
            .await?;

            if let (Some(validated), Some(stored)) = (screenshot.as_ref(), stored_object.as_ref()) {
                create!(FeedbackAttachment {
                    feedback_id: feedback.id,
                    workspace_id: Some(scope.workspace_id),
                    disk: stored.disk.as_str(),
                    storage_key: stored.storage_key.as_str(),
                    content_type: validated.content_type(),
                    size_bytes: validated.size_bytes,
                    width: validated.width,
                    height: validated.height,
                })
                .await?;
            }

            if let Some(project_webhook_id) = active_project_webhook_id(scope.project_id, scope.workspace_id).await? {
                let now = laravel::now();
                let delivery_id = db::table("webhook_deliveries")
                    .insert_get_id(
                        values! {
                            workspace_id: scope.workspace_id,
                            project_webhook_id: project_webhook_id,
                            project_id: scope.project_id,
                            feedback_id: feedback.id,
                            event_type: "feedback.submitted",
                            category: feedback.category,
                            previous_status: None::<String>,
                            status: feedback.status.as_str(),
                            delivery_status: "queued",
                            attempts: 0,
                            failure_detail: None::<String>,
                            delivery_started_at: None::<laravel::time::Timestamp>,
                            delivered_at: None::<laravel::time::Timestamp>,
                            created_at: now.clone(),
                            updated_at: now,
                        },
                        "id",
                    )
                    .await?;
                let webhook_delivery_id = u64::try_from(delivery_id).map_err(|_| laravel::abort(500))?;
                return Ok(Some(SendWebhookDelivery::new(webhook_delivery_id, scope.workspace_id)));
            }
            Ok(None)
        })
        .await;

        let delivery_job = match tx_result {
            Ok(job) => job,
            Err(error) => {
                if let Some(stored) = stored_object {
                    attachment_storage::delete_objects_best_effort(&[(stored.disk, stored.storage_key)]).await;
                }
                return Err(error);
            }
        };

        if let Some(job) = delivery_job {
            job.dispatch_recoverably().await;
        }

        Ok(())
    }
}
