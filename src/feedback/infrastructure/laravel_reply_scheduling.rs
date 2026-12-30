use laravel::model::create;

use crate::feedback::application::schedule_reply::{QueuedReply, ReplyDispatcher, ReplySchedulingStore};
use crate::feedback::domain::reply_request::{
    InvalidReply, MAX_REPLIES_PER_FEEDBACK, REPLY_SUBJECT, ReplyDraft, reply_body,
};
use crate::jobs::SendFeedbackReply;
use crate::models::{Feedback, FeedbackReply, Project};

use super::postgres_workspace;

pub(crate) struct LaravelReplyScheduling {
    pub(crate) workspace_id: u64,
    pub(crate) project_id: u64,
    pub(crate) feedback_id: u64,
}

impl ReplySchedulingStore for LaravelReplyScheduling {
    type Error = laravel::Error;

    async fn persist(&self, draft: ReplyDraft) -> laravel::Result<Option<QueuedReply>> {
        postgres_workspace::transaction(self.workspace_id, async move || {
            let project = Project::first_where(
                Project::id.eq(self.project_id) & Project::workspace_id.eq(Some(self.workspace_id)),
            )
            .await?
            .ok_or_else(|| laravel::abort(404))?;
            // Lock the feedback row for the rest of the transaction, before
            // the idempotency lookup and the reply-cap count below. Without
            // it, concurrent requests could each count fewer than the cap
            // and queue replies past it (or race the same idempotency key).
            let feedback = Feedback::query()
                .filter(Feedback::project_id.eq(project.id) & Feedback::id.eq(self.feedback_id))
                .lock_for_update()
                .first()
                .await?
                .ok_or_else(|| laravel::abort(404))?;

            let prepared = match draft.prepare(feedback.reply_consent_at.is_some(), feedback.email.as_deref()) {
                Ok(prepared) => prepared,
                Err(InvalidReply::MissingConsent) => {
                    laravel::validation::invalid!(email => "This visitor did not opt in to an email reply.");
                }
                Err(InvalidReply::MissingRecipient) => {
                    laravel::validation::invalid!(email => "This visitor did not provide an email address.");
                }
                Err(InvalidReply::EmptyBody) => {
                    laravel::validation::invalid!(body => "Enter a reply.");
                }
                Err(InvalidReply::EmptyKey) => {
                    laravel::validation::invalid!(idempotency_key => "Enter a valid request key.");
                }
            };

            if let Some(reply) = FeedbackReply::query()
                .filter(FeedbackReply::feedback_id.eq(feedback.id))
                .filter(FeedbackReply::idempotency_key.eq(prepared.idempotency_key))
                .first()
                .await?
            {
                return Ok((reply.status == "queued").then_some(QueuedReply {
                    reply_id: reply.id,
                    workspace_id: self.workspace_id,
                }));
            }

            // After the idempotency check, so retries of an already queued
            // reply are never blocked by the cap they themselves consumed.
            let delivered_or_queued = FeedbackReply::query()
                .filter(FeedbackReply::feedback_id.eq(feedback.id))
                .filter(FeedbackReply::status.is_in(["queued", "sent"]))
                .count()
                .await?;
            if delivered_or_queued >= MAX_REPLIES_PER_FEEDBACK {
                // A distinct error key, not `body`: the UI maps `body`
                // errors to the length message, which would mask the limit.
                laravel::validation::invalid!(
                    reply_limit => "This feedback item has reached the reply limit for its unverified address."
                );
            }

            let reply = create!(FeedbackReply {
                feedback_id: feedback.id,
                workspace_id: Some(self.workspace_id),
                idempotency_key: prepared.idempotency_key,
                to_email: prepared.recipient,
                subject: REPLY_SUBJECT,
                body: reply_body(prepared.body),
                status: "queued",
                delivery_attempts: 0,
            })
            .await?;
            Ok(Some(QueuedReply {
                reply_id: reply.id,
                workspace_id: self.workspace_id,
            }))
        })
        .await
    }
}

pub(crate) struct LaravelReplyDispatcher;

impl ReplyDispatcher<laravel::Error> for LaravelReplyDispatcher {
    async fn dispatch(&self, reply: QueuedReply) -> laravel::Result<()> {
        SendFeedbackReply {
            feedback_reply_id: reply.reply_id,
            workspace_id: Some(reply.workspace_id),
        }
        .dispatch()
        .await?;
        Ok(())
    }
}
