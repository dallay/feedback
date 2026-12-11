use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use laravel::db;
use laravel::mail::{self, Message};
use laravel::model::update;
use laravel::time::{Dates, ToSpan};

use crate::models::{Feedback, FeedbackReply};

const MAX_DELIVERY_ATTEMPTS: i32 = 3;
const PROVIDER_FAILURE_DETAIL: &str = "The configured email provider could not deliver this reply.";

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplyDeliveryOutcome {
    Complete,
    LeaseActive,
}

enum ClaimOutcome {
    Claimed(i32),
    Complete,
    LeaseActive,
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

    pub async fn deliver_reply(&self, reply_id: u64) -> laravel::Result<ReplyDeliveryOutcome> {
        let lease_expired_before = laravel::now().minus(5.minutes()).timestamp();
        let claim = db::transaction_with_attempts(3, async |_| {
            let mut reply = FeedbackReply::query()
                .filter(FeedbackReply::id.eq(reply_id))
                .lock_for_update()
                .first()
                .await?
                .ok_or_else(|| laravel::abort(404))?;

            if reply.status != "queued" {
                return Ok(ClaimOutcome::Complete);
            }
            if reply
                .delivery_started_at
                .as_ref()
                .is_some_and(|started_at| started_at > &lease_expired_before)
            {
                return Ok(ClaimOutcome::LeaseActive);
            }
            if reply.delivery_attempts >= MAX_DELIVERY_ATTEMPTS {
                update!(reply {
                    status: "failed",
                    failure_detail: Some(PROVIDER_FAILURE_DETAIL),
                    delivery_started_at: None,
                })
                .await?;
                return Ok(ClaimOutcome::Complete);
            }

            let attempt = reply.delivery_attempts + 1;
            update!(reply {
                delivery_attempts: attempt,
                delivery_started_at: Some(laravel::now()),
            })
            .await?;

            Ok(ClaimOutcome::Claimed(attempt))
        })
        .await?;
        let mut delivery_attempt = match claim {
            ClaimOutcome::Claimed(attempt) => attempt,
            ClaimOutcome::Complete => return Ok(ReplyDeliveryOutcome::Complete),
            ClaimOutcome::LeaseActive => return Ok(ReplyDeliveryOutcome::LeaseActive),
        };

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
                delivery_started_at: None,
            })
            .await?;
            return Ok(ReplyDeliveryOutcome::Complete);
        }

        loop {
            match self.send_email(&reply.to_email, &reply.subject, &reply.body).await {
                Ok(provider_message_id) => {
                    update!(reply {
                        status: "sent",
                        provider_message_id,
                        failure_detail: None,
                        delivery_started_at: None,
                        sent_at: Some(laravel::now()),
                    })
                    .await?;
                    return Ok(ReplyDeliveryOutcome::Complete);
                }
                Err(_) if delivery_attempt < MAX_DELIVERY_ATTEMPTS => {
                    delivery_attempt += 1;
                    update!(reply {
                        delivery_attempts: delivery_attempt
                    })
                    .await?;
                }
                Err(_) => {
                    update!(reply {
                        status: "failed",
                        failure_detail: Some(PROVIDER_FAILURE_DETAIL),
                        delivery_started_at: None,
                    })
                    .await?;
                    return Ok(ReplyDeliveryOutcome::Complete);
                }
            }
        }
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
