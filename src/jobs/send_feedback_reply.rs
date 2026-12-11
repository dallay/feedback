use laravel::container::Inject;
use laravel::queue::job;

use crate::services::FeedbackReplyMailer;

#[derive(laravel::queue::Queueable)]
pub struct SendFeedbackReply {
    pub feedback_reply_id: u64,
}

#[job(tries = 1)]
impl SendFeedbackReply {
    async fn handle(self, mailer: Inject<FeedbackReplyMailer>) -> laravel::Result<()> {
        mailer.deliver_reply(self.feedback_reply_id).await
    }
}
