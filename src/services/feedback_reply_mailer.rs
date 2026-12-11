use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use laravel::db;
use laravel::mail::{self, Message};
use laravel::model::update;

use crate::models::{Feedback, FeedbackReply};

pub type ReplyTransportFuture<'a> =
    Pin<Box<dyn Future<Output = Result<Option<String>, ReplyTransportError>> + Send + 'a>>;

pub trait ReplyTransport: Send + Sync + 'static {
    fn send<'a>(&'a self, to: &'a str, subject: &'a str, body: &'a str) -> ReplyTransportFuture<'a>;
}

#[derive(Clone, Copy, Debug)]
pub struct ReplyTransportError;

#[derive(Clone)]
pub struct FeedbackReplyMailer {
    transport: Arc<dyn ReplyTransport>,
}

impl FeedbackReplyMailer {
    pub fn configured() -> Self {
        Self::new(Arc::new(LaravelReplyTransport))
    }

    pub fn new(transport: Arc<dyn ReplyTransport>) -> Self {
        Self { transport }
    }

    pub async fn send_email(&self, to: &str, subject: &str, body: &str) -> Result<Option<String>, ReplyTransportError> {
        self.transport.send(to, subject, body).await
    }

    pub async fn deliver_reply(&self, reply_id: u64) -> laravel::Result<()> {
        // Roll back the claim if a prerequisite fails, and commit it before calling the transport.
        let reply = db::transaction(async |_| {
            let claimed = FeedbackReply::query()
                .filter(FeedbackReply::id.eq(reply_id))
                .filter(FeedbackReply::status.eq("queued"))
                .filter(FeedbackReply::delivery_started_at.is_null())
                .update()
                .delivery_started_at(Some(laravel::now()))
                .await?;
            if claimed == 0 {
                return Ok(None);
            }

            let mut reply = FeedbackReply::find_or_fail(reply_id).await?;
            let feedback = Feedback::find_or_fail(reply.feedback_id).await?;
            let recipient = feedback
                .email
                .as_deref()
                .map(str::trim)
                .filter(|email| !email.is_empty());
            if feedback.reply_consent_at.is_none() || recipient != Some(reply.to_email.as_str()) {
                update!(reply {
                    status: "failed",
                    failure_detail: Some("Reply authorization is no longer available."),
                })
                .await?;
                return Ok(None);
            }

            Ok(Some(reply))
        })
        .await?;
        let Some(mut reply) = reply else {
            return Ok(());
        };

        match self.send_email(&reply.to_email, &reply.subject, &reply.body).await {
            Ok(provider_message_id) => {
                update!(reply {
                    status: "sent",
                    provider_message_id,
                    failure_detail: None,
                    sent_at: Some(laravel::now()),
                })
                .await?;
            }
            Err(_) => {
                update!(reply {
                    status: "failed",
                    failure_detail: Some("The configured email provider could not deliver this reply."),
                })
                .await?;
            }
        }

        Ok(())
    }
}

struct LaravelReplyTransport;

impl ReplyTransport for LaravelReplyTransport {
    fn send<'a>(&'a self, to: &'a str, subject: &'a str, body: &'a str) -> ReplyTransportFuture<'a> {
        Box::pin(async move {
            let sent = mail::to(to)
                .send(Message::new().subject(subject).text(body))
                .await
                .map_err(|_| ReplyTransportError)?;

            Ok(sent.id().map(str::to_owned))
        })
    }
}
