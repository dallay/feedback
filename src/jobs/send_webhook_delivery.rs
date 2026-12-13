use laravel::container::Inject;
use laravel::queue::{Attempt, job};
use laravel::time::ToSpan;

use crate::services::{WebhookDeliveryOutcome, WebhookDeliveryService};

#[derive(laravel::queue::Queueable)]
pub struct SendWebhookDelivery {
    pub webhook_delivery_id: u64,
    #[serde(default)]
    pub workspace_id: Option<u64>,
}

#[job(retry_for = 30.minutes(), max_errors = 3, timeout = 30.seconds())]
impl SendWebhookDelivery {
    async fn handle(self, service: Inject<WebhookDeliveryService>, attempt: &Attempt) -> laravel::Result<()> {
        if matches!(
            service.deliver(self.webhook_delivery_id, self.workspace_id).await?,
            WebhookDeliveryOutcome::LeaseActive | WebhookDeliveryOutcome::RetryScheduled
        ) {
            attempt.release(1.minutes());
        }

        Ok(())
    }
}
