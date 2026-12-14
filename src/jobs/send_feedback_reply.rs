use laravel::container::Inject;
use laravel::queue::{Attempt, job};
use laravel::time::ToSpan;

use crate::services::{FeedbackReplyMailer, ReplyDeliveryOutcome};

#[derive(laravel::queue::Queueable)]
pub struct SendFeedbackReply {
    pub feedback_reply_id: u64,
    #[serde(default)]
    pub workspace_id: Option<u64>,
}

#[job(retry_for = 20.minutes(), max_errors = 3, timeout = 4.minutes())]
impl SendFeedbackReply {
    async fn handle(self, mailer: Inject<FeedbackReplyMailer>, attempt: &Attempt) -> laravel::Result<()> {
        if mailer.deliver_reply(self.feedback_reply_id, self.workspace_id).await? == ReplyDeliveryOutcome::LeaseActive {
            attempt.release(5.minutes());
        }

        Ok(())
    }
}
