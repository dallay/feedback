pub(crate) mod widget_scope;
pub(crate) mod workspace_activity;
pub(crate) mod workspaces;

pub use crate::feedback::application::deliver_reply::{
    ReplyDeliveryOutcome, ReplyTransport, ReplyTransportError, ReplyTransportFuture,
};
pub use crate::feedback::infrastructure::laravel_reply_delivery::FeedbackReplyMailer;
pub use crate::webhooks::application::{
    WebhookAddressFuture, WebhookAddressResolver, WebhookDeliveryOutcome, WebhookDeliveryService, WebhookRequest,
    WebhookTransport, WebhookTransportError, WebhookTransportFuture,
};

#[cfg(test)]
pub(crate) async fn ensure_postgres_migrated(app: &laravel::Application) {
    use laravel::testing::prelude::*;
    use tokio::sync::OnceCell;

    static MIGRATED: OnceCell<()> = OnceCell::const_new();
    MIGRATED
        .get_or_init(|| async {
            app.command("migrate").await.assert_successful();
        })
        .await;
}
