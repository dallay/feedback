use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use laravel::db::{self, col};
use laravel::mail::{self, Message};
use laravel::model::update;
use laravel::time::{Dates, ToSpan};

use crate::models::{Feedback, FeedbackReply};

const PROVIDER_FAILURE_DETAIL: &str = "The configured email provider could not confirm delivery.";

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
    Claimed(Box<FeedbackReply>),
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

    pub async fn deliver_reply(
        &self,
        reply_id: u64,
        workspace_id: Option<u64>,
    ) -> laravel::Result<ReplyDeliveryOutcome> {
        // Old envelopes predate workspace IDs and can address only the backfilled legacy workspace.
        let workspace_id = match workspace_id {
            Some(id) => id,
            None => super::workspaces::legacy_workspace_id().await?,
        };
        let lease_expired_before = laravel::now().minus(5.minutes()).timestamp();
        let claim = db::transaction_with_attempts(3, async |_| {
            let Some(mut reply) = reply_in_workspace(reply_id, workspace_id).await? else {
                return Ok(ClaimOutcome::Complete);
            };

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
            // An expired lease cannot tell us whether the provider accepted the message.
            if reply.delivery_attempts > 0 {
                update!(reply {
                    status: "failed",
                    failure_detail: Some(PROVIDER_FAILURE_DETAIL),
                    delivery_started_at: None,
                })
                .await?;
                return Ok(ClaimOutcome::Complete);
            }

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
                return Ok(ClaimOutcome::Complete);
            }

            update!(reply {
                delivery_attempts: 1,
                delivery_started_at: Some(laravel::now()),
            })
            .await?;

            // Keep the persisted timestamp, which can have less precision than the application clock.
            let claimed = reply_in_workspace(reply_id, workspace_id)
                .await?
                .ok_or_else(|| laravel::abort(404))?;
            Ok(ClaimOutcome::Claimed(Box::new(claimed)))
        })
        .await?;
        let reply = match claim {
            ClaimOutcome::Claimed(reply) => reply,
            ClaimOutcome::Complete => return Ok(ReplyDeliveryOutcome::Complete),
            ClaimOutcome::LeaseActive => return Ok(ReplyDeliveryOutcome::LeaseActive),
        };

        // Do not hold a database transaction during provider I/O.
        let delivery = self.send_email(&reply.to_email, &reply.subject, &reply.body).await;
        db::transaction(async |_| {
            let Some(mut current) = reply_in_workspace(reply_id, workspace_id).await? else {
                return Ok(());
            };
            if current.status != "queued" || current.delivery_started_at != reply.delivery_started_at {
                return Ok(());
            }

            match delivery {
                Ok(provider_message_id) => {
                    update!(current {
                        status: "sent",
                        provider_message_id,
                        failure_detail: None,
                        delivery_started_at: None,
                        sent_at: Some(laravel::now()),
                    })
                    .await?;
                }
                Err(_) => {
                    update!(current {
                        status: "failed",
                        failure_detail: Some(PROVIDER_FAILURE_DETAIL),
                        delivery_started_at: None,
                    })
                    .await?;
                }
            }
            Ok(())
        })
        .await?;
        Ok(ReplyDeliveryOutcome::Complete)
    }
}

/// Resolve only IDs through the ownership chain before reading any reply content.
async fn reply_in_workspace(reply_id: u64, workspace_id: u64) -> laravel::Result<Option<FeedbackReply>> {
    let feedback_id: Option<u64> = db::table("feedback_replies")
        .join("feedbacks", col("feedback_replies.feedback_id").eq(col("feedbacks.id")))
        .join("projects", col("feedbacks.project_id").eq(col("projects.id")))
        .filter(col("feedback_replies.id").eq(reply_id))
        .filter(col("projects.workspace_id").eq(workspace_id))
        .lock_for_update()
        .value("feedback_replies.feedback_id")
        .await?;
    let Some(feedback_id) = feedback_id else {
        return Ok(None);
    };

    FeedbackReply::query()
        .filter(FeedbackReply::id.eq(reply_id) & FeedbackReply::feedback_id.eq(feedback_id))
        .first()
        .await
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
