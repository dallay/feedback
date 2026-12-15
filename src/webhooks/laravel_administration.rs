use laravel::model::{create, update};

use crate::feedback::infrastructure::postgres_workspace;
use crate::jobs::SendWebhookDelivery;
use crate::models::{Project, ProjectWebhook, WebhookDelivery};
use crate::webhooks::administration::{DeliveryId, WebhookAdmin};
use crate::webhooks::domain::EndpointUrl;

pub(crate) struct LaravelWebhookAdmin {
    pub(crate) workspace_id: u64,
    pub(crate) project_id: u64,
}

impl LaravelWebhookAdmin {
    async fn project(&self, project_id: u64) -> laravel::Result<Project> {
        Project::first_where(Project::id.eq(project_id) & Project::workspace_id.eq(Some(self.workspace_id)))
            .await?
            .ok_or_else(|| laravel::abort(404))
    }
}

impl WebhookAdmin for LaravelWebhookAdmin {
    type Error = laravel::Error;

    async fn save(&self, endpoint_url: EndpointUrl) -> laravel::Result<Option<String>> {
        let Self {
            workspace_id,
            project_id,
        } = *self;
        postgres_workspace::transaction(workspace_id, async || {
            let project = self.project(project_id).await?;
            if let Some(mut webhook) = ProjectWebhook::first_where(
                ProjectWebhook::project_id.eq(project.id) & ProjectWebhook::workspace_id.eq(Some(workspace_id)),
            )
            .await?
            {
                update!(webhook {
                    endpoint_url: endpoint_url.as_str(),
                    active: true,
                })
                .await?;
                Ok(None)
            } else {
                let secret = generate_secret()?;
                let secret_ciphertext = laravel::crypt::encrypt_string(&secret)?;
                create!(ProjectWebhook {
                    workspace_id: Some(workspace_id),
                    project_id: project.id,
                    endpoint_url: endpoint_url.as_str(),
                    secret_ciphertext: &secret_ciphertext,
                    active: true,
                })
                .await?;
                Ok(Some(secret))
            }
        })
        .await
    }

    async fn rotate(&self) -> laravel::Result<String> {
        let Self {
            workspace_id,
            project_id,
        } = *self;
        let secret = generate_secret()?;
        let secret_ciphertext = laravel::crypt::encrypt_string(&secret)?;
        postgres_workspace::transaction(workspace_id, async || {
            self.project(project_id).await?;
            let Some(mut webhook) = ProjectWebhook::first_where(
                ProjectWebhook::project_id.eq(project_id) & ProjectWebhook::workspace_id.eq(Some(workspace_id)),
            )
            .await?
            else {
                return Err(laravel::abort(404));
            };
            update!(webhook {
                secret_ciphertext: &secret_ciphertext
            })
            .await?;
            Ok(())
        })
        .await?;
        Ok(secret)
    }

    async fn disable(&self) -> laravel::Result<()> {
        let Self {
            workspace_id,
            project_id,
        } = *self;
        postgres_workspace::transaction(workspace_id, async || {
            self.project(project_id).await?;
            if let Some(mut webhook) = ProjectWebhook::first_where(
                ProjectWebhook::project_id.eq(project_id) & ProjectWebhook::workspace_id.eq(Some(workspace_id)),
            )
            .await?
            {
                update!(webhook { active: false }).await?;
            }
            Ok(())
        })
        .await
    }

    async fn reserve_retry(&self, delivery_id: u64) -> laravel::Result<DeliveryId> {
        let Self {
            workspace_id,
            project_id,
        } = *self;
        let delivery_id = postgres_workspace::transaction(workspace_id, async || {
            self.project(project_id).await?;
            let Some(mut delivery) = WebhookDelivery::query()
                .filter(
                    WebhookDelivery::id.eq(delivery_id)
                        & WebhookDelivery::project_id.eq(project_id)
                        & WebhookDelivery::workspace_id.eq(Some(workspace_id)),
                )
                .lock_for_update()
                .first()
                .await?
            else {
                return Err(laravel::abort(404));
            };
            if delivery.delivery_status != "failed" {
                return Err(laravel::abort(409));
            }
            ProjectWebhook::first_where(
                ProjectWebhook::id.eq(delivery.project_webhook_id)
                    & ProjectWebhook::project_id.eq(project_id)
                    & ProjectWebhook::workspace_id.eq(Some(workspace_id))
                    & ProjectWebhook::active.eq(true),
            )
            .await?
            .filter(|webhook| webhook.active)
            .ok_or_else(|| laravel::abort(409))?;

            update!(delivery {
                delivery_status: "queued",
                attempts: 0,
                // Invalidate the prior job before reserving a new dispatch after commit.
                dispatch_generation: -delivery.dispatch_generation.max(1),
                failure_detail: None,
                delivery_started_at: None,
                delivered_at: None,
            })
            .await?;
            Ok(delivery.id)
        })
        .await?;
        Ok(DeliveryId {
            delivery_id,
            workspace_id,
        })
    }

    async fn dispatch_retry(&self, id: DeliveryId) {
        SendWebhookDelivery::new(id.delivery_id, id.workspace_id)
            .dispatch_recoverably()
            .await;
    }
}

fn generate_secret() -> laravel::Result<String> {
    let mut bytes = [0; 32];
    getrandom::fill(&mut bytes).map_err(|_| laravel::abort(500))?;
    Ok(format!("whsec_{}", hex::encode(bytes)))
}
