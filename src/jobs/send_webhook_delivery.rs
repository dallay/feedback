use laravel::container::Inject;
use laravel::queue::{Attempt, job};
use laravel::time::ToSpan;

use crate::services::{WebhookDeliveryOutcome, WebhookDeliveryService};
use crate::webhooks::laravel_adapter;

#[derive(laravel::queue::Queueable)]
pub struct SendWebhookDelivery {
    pub webhook_delivery_id: u64,
    #[serde(default)]
    pub workspace_id: Option<u64>,
    #[serde(default)]
    pub dispatch_generation: i64,
}

impl SendWebhookDelivery {
    pub(crate) fn new(webhook_delivery_id: u64, workspace_id: u64) -> Self {
        Self {
            webhook_delivery_id,
            workspace_id: Some(workspace_id),
            dispatch_generation: 0,
        }
    }

    pub(crate) async fn dispatch_recoverably(mut self) {
        let Some(workspace_id) = self.workspace_id else {
            return;
        };
        let delivery_id = self.webhook_delivery_id;
        let result = async {
            if let Some(generation) = laravel_adapter::reserve_dispatch(delivery_id, workspace_id).await? {
                self.dispatch_generation = generation;
                self.dispatch().await?;
            }
            Ok::<(), laravel::Error>(())
        }
        .await;
        if result.is_err() {
            // The reservation expires even if the process stops before enqueueing.
            tracing::warn!(
                delivery_id,
                workspace_id,
                "Webhook dispatch failed; recovery will reconsider the delivery"
            );
        }
    }
}

#[job(retry_for = 30.minutes(), max_errors = 3, timeout = 30.seconds())]
impl SendWebhookDelivery {
    async fn handle(self, service: Inject<WebhookDeliveryService>, attempt: &Attempt) -> laravel::Result<()> {
        if matches!(
            laravel_adapter::deliver(
                &service,
                self.webhook_delivery_id,
                self.workspace_id,
                Some(self.dispatch_generation)
            )
            .await?,
            WebhookDeliveryOutcome::LeaseActive | WebhookDeliveryOutcome::RetryScheduled
        ) {
            attempt.release(1.minutes());
        }

        Ok(())
    }

    async fn failed(self, _error: &laravel::Error) -> laravel::Result<()> {
        if let Some(workspace_id) = self.workspace_id {
            laravel_adapter::fail_dispatch(self.webhook_delivery_id, workspace_id, self.dispatch_generation).await?;
        }
        Ok(())
    }
}
