use laravel::db::{self, values};
use laravel::model::create;
use laravel::time::ToSpan;

use crate::config::attachments as attachment_config;
use crate::feedback::application::submit_feedback::FeedbackIntakeStore;
use crate::feedback::domain::submission::Submission;
use crate::jobs::SendWebhookDelivery;
use crate::models::Feedback;
use crate::services::widget_scope::WidgetScope;
use crate::webhooks::laravel_adapter::active_project_webhook_id;

use super::{attachment_storage, postgres_workspace};

pub(crate) struct LaravelFeedbackIntake<'a> {
    pub(crate) scope: WidgetScope,
    pub(crate) origin: &'a str,
}

impl FeedbackIntakeStore for LaravelFeedbackIntake<'_> {
    type Error = laravel::Error;

    async fn persist(&self, form: Submission) -> laravel::Result<()> {
        let scope = &self.scope;
        let origin = self.origin;
        let reply_consent_at = if form.reply_consent { Some(laravel::now()) } else { None };
        let reproduction_context = form.reproduction_context;
        let stored_screenshot = if let Some(screenshot) = form.screenshot.as_ref() {
            let stored = attachment_storage::put_screenshot(scope.workspace_id, scope.project_id, screenshot).await?;
            let byte_size = i64::try_from(screenshot.bytes.len()).map_err(|_| laravel::abort(500))?;
            Some((stored, screenshot.format.mime_type(), byte_size))
        } else {
            None
        };

        let cleanup_target = stored_screenshot
            .as_ref()
            .map(|(stored, _, _)| (stored.disk.clone(), stored.path.clone()));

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

            if let Some((stored, mime_type, byte_size)) = stored_screenshot.as_ref() {
                let now = laravel::now().timestamp();
                let expires_at = now
                    .checked_add(attachment_config::retention_seconds().seconds())
                    .map_err(|_| laravel::abort(500))?;
                db::table("feedback_attachments")
                    .insert(values! {
                        feedback_id: feedback.id,
                        project_id: scope.project_id,
                        workspace_id: scope.workspace_id,
                        disk: stored.disk.as_str(),
                        storage_path: stored.path.as_str(),
                        mime_type: *mime_type,
                        byte_size: *byte_size,
                        expires_at: expires_at,
                        created_at: now,
                        updated_at: now,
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
                if let Some(target) = cleanup_target {
                    attachment_storage::delete_best_effort(&[target]).await;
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
