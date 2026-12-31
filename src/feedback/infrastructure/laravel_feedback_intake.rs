use laravel::db::{self, values};
use laravel::model::create;
use laravel::time::ToSpan;
use tracing::warn;

use crate::config::attachments as attachment_config;
use crate::feedback::application::submit_feedback::FeedbackIntakeStore;
use crate::feedback::domain::submission::Submission;
use crate::jobs::SendWebhookDelivery;
use crate::models::Feedback;
use crate::services::widget_scope::WidgetScope;
use crate::webhooks::laravel_adapter::active_project_webhook_id;

use super::{attachment_storage, laravel_feedback_attachments, postgres_workspace};

// Lease window for an in-flight upload before scheduled recovery treats the object as an orphan.
const UPLOAD_ORPHAN_LEASE_SECONDS: i64 = 10 * 60;

pub(crate) struct LaravelFeedbackIntake<'a> {
    pub(crate) scope: WidgetScope,
    pub(crate) origin: &'a str,
}

struct PreparedScreenshot {
    stored: attachment_storage::StoredObject,
    mime_type: &'static str,
    byte_size: i64,
    width: i32,
    height: i32,
}

async fn upload_with_durable_lease(
    scope: &WidgetScope,
    screenshot: &crate::feedback::domain::attachment::SanitizedScreenshot,
) -> laravel::Result<PreparedScreenshot> {
    let stored =
        attachment_storage::prepare_object_target(scope.workspace_id, scope.project_id, screenshot.format.extension())?;
    let byte_size = i64::try_from(screenshot.bytes.len()).map_err(|_| laravel::abort(500))?;
    let width = i32::try_from(screenshot.width).map_err(|_| laravel::abort(500))?;
    let height = i32::try_from(screenshot.height).map_err(|_| laravel::abort(500))?;

    let lease_until = laravel::now()
        .timestamp()
        .checked_add(UPLOAD_ORPHAN_LEASE_SECONDS.seconds())
        .map_err(|_| laravel::abort(500))?;
    let lease_disk = stored.disk.clone();
    let lease_path = stored.path.clone();
    postgres_workspace::transaction(scope.workspace_id, async move || {
        laravel_feedback_attachments::enqueue_deletion_intent(
            scope.workspace_id,
            &lease_disk,
            &lease_path,
            laravel_feedback_attachments::STATE_UPLOAD_LEASE,
            lease_until,
        )
        .await
    })
    .await?;

    if let Err(error) = attachment_storage::write_object(&stored, screenshot.bytes.clone()).await {
        let _ =
            laravel_feedback_attachments::cleanup_aborted_upload_lease(scope.workspace_id, &stored.disk, &stored.path)
                .await;
        return Err(error);
    }

    Ok(PreparedScreenshot {
        stored,
        mime_type: screenshot.format.mime_type(),
        byte_size,
        width,
        height,
    })
}

impl FeedbackIntakeStore for LaravelFeedbackIntake<'_> {
    type Error = laravel::Error;

    async fn persist(&self, form: Submission) -> laravel::Result<()> {
        let scope = &self.scope;
        let origin = self.origin;
        let reply_consent_at = if form.reply_consent { Some(laravel::now()) } else { None };
        let reproduction_context = form.reproduction_context;
        let stored_screenshot = if let Some(screenshot) = form.screenshot.as_ref() {
            Some(upload_with_durable_lease(scope, screenshot).await?)
        } else {
            None
        };

        let cleanup_target = stored_screenshot
            .as_ref()
            .map(|prepared| (prepared.stored.disk.clone(), prepared.stored.path.clone()));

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

            if let Some(prepared) = stored_screenshot.as_ref() {
                // Uploader commit fence: atomically consume the `upload_lease` row inside the
                // committing transaction. If a recovery worker already claimed or reclaimed it,
                // abort and roll back so a worker can never delete a live attachment.
                let lease_consumed =
                    laravel_feedback_attachments::consume_upload_lease_in_tx(scope.workspace_id, &prepared.stored.path)
                        .await?;
                if !lease_consumed {
                    return Err(laravel::abort(503));
                }

                let now = laravel::now().timestamp();
                let expires_at = now
                    .checked_add(attachment_config::retention_seconds().seconds())
                    .map_err(|_| laravel::abort(500))?;
                db::table("feedback_attachments")
                    .insert(values! {
                        feedback_id: feedback.id,
                        project_id: scope.project_id,
                        workspace_id: scope.workspace_id,
                        disk: prepared.stored.disk.as_str(),
                        storage_path: prepared.stored.path.as_str(),
                        mime_type: prepared.mime_type,
                        byte_size: prepared.byte_size,
                        width: prepared.width,
                        height: prepared.height,
                        expires_at: expires_at,
                        deleted_at: None::<laravel::time::Timestamp>,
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
                if let Some((disk, path)) = cleanup_target
                    && let Err(cleanup_error) =
                        laravel_feedback_attachments::cleanup_aborted_upload_lease(scope.workspace_id, &disk, &path)
                            .await
                {
                    warn!(
                        disk = %disk,
                        path = %path,
                        error = %cleanup_error,
                        "failed to clean up screenshot after DB rollback; retained in attachment_deletions for retry"
                    );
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
