use std::sync::Arc;

use laravel::db::{self, col};
use laravel::mail::{self, Message};
use laravel::model::update;
use laravel::time::{Dates, Timestamp, ToSpan};

use super::postgres_workspace;
use crate::feedback::application::deliver_reply::{
    Claim, ReplyDeliveryOutcome, ReplyDeliveryStore, ReplyTransport, ReplyTransportError, ReplyTransportFuture,
    deliver_reply,
};
use crate::feedback::domain::reply_delivery::{ReplyEligibility, reply_authorized, reply_eligibility};
use crate::models::{Feedback, FeedbackReply};
use crate::services::workspace_activity;

const PROVIDER_FAILURE_DETAIL: &str = "The configured email provider could not confirm delivery.";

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

    pub async fn deliver_reply(
        &self,
        reply_id: u64,
        workspace_id: Option<u64>,
    ) -> laravel::Result<ReplyDeliveryOutcome> {
        deliver_reply(&LaravelReplyStore, self.transport.as_ref(), reply_id, workspace_id).await
    }
}

struct LaravelReplyStore;

struct ScopedLease {
    reply_id: u64,
    workspace_id: u64,
    started_at: Timestamp,
}

impl ReplyDeliveryStore for LaravelReplyStore {
    type Lease = ScopedLease;
    type Error = laravel::Error;

    async fn claim(&self, reply_id: u64, workspace_id: Option<u64>) -> laravel::Result<Claim<ScopedLease>> {
        // Old envelopes predate workspace IDs and can address only the backfilled legacy workspace.
        let workspace_id = match workspace_id {
            Some(id) => id,
            None => crate::services::workspaces::legacy_workspace_id().await?,
        };
        let lease_expired_before = laravel::now().minus(5.minutes()).timestamp();
        postgres_workspace::transaction_with_attempts(3, workspace_id, async || {
            if !workspace_activity::is_active(workspace_id).await? {
                return Ok(Claim::Complete);
            }
            let Some(mut reply) = reply_in_workspace(reply_id, workspace_id).await? else {
                return Ok(Claim::Complete);
            };

            let active_lease = reply
                .delivery_started_at
                .is_some_and(|started_at| started_at > lease_expired_before);
            match reply_eligibility(reply.status == "queued", active_lease, reply.delivery_attempts) {
                ReplyEligibility::Complete => return Ok(Claim::Complete),
                ReplyEligibility::WaitForLease => return Ok(Claim::LeaseActive),
                ReplyEligibility::MarkUnconfirmed => {
                    update!(reply {
                        status: "failed",
                        failure_detail: Some(PROVIDER_FAILURE_DETAIL),
                        delivery_started_at: None,
                    })
                    .await?;
                    return Ok(Claim::Complete);
                }
                ReplyEligibility::CheckConsent => {}
            }

            let feedback = Feedback::find_or_fail(reply.feedback_id).await?;
            if !reply_authorized(
                feedback.reply_consent_at.is_some(),
                feedback.email.as_deref(),
                &reply.to_email,
            ) {
                update!(reply {
                    status: "failed",
                    failure_detail: Some("Reply authorization is no longer available."),
                    delivery_started_at: None,
                })
                .await?;
                return Ok(Claim::Complete);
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
            let started_at = claimed.delivery_started_at.ok_or_else(|| laravel::abort(500))?;
            Ok(Claim::Claimed {
                lease: ScopedLease {
                    reply_id,
                    workspace_id,
                    started_at,
                },
                to: claimed.to_email,
                subject: claimed.subject,
                body: claimed.body,
            })
        })
        .await
    }

    async fn can_send(&self, lease: &ScopedLease) -> laravel::Result<bool> {
        postgres_workspace::transaction(lease.workspace_id, async || {
            Ok(workspace_activity::is_active(lease.workspace_id).await?
                && reply_in_workspace(lease.reply_id, lease.workspace_id)
                    .await?
                    .is_some_and(|reply| {
                        reply.status == "queued" && reply.delivery_started_at == Some(lease.started_at)
                    }))
        })
        .await
    }

    async fn finalize(
        &self,
        lease: ScopedLease,
        delivery: Result<Option<String>, ReplyTransportError>,
    ) -> laravel::Result<()> {
        postgres_workspace::transaction(lease.workspace_id, async || {
            let Some(mut current) = reply_in_workspace(lease.reply_id, lease.workspace_id).await? else {
                return Ok(());
            };
            if current.status != "queued" || current.delivery_started_at != Some(lease.started_at) {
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
        .await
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
