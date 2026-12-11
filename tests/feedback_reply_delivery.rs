use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use app::models::{Feedback, FeedbackReply};
use app::services::{FeedbackReplyMailer, ReplyTransport, ReplyTransportError, ReplyTransportFuture};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;

struct StubReplyTransport {
    should_fail: bool,
    sent: Mutex<Vec<(String, String, String)>>,
}

impl StubReplyTransport {
    fn new(should_fail: bool) -> Self {
        Self {
            should_fail,
            sent: Mutex::new(Vec::new()),
        }
    }
}

impl ReplyTransport for StubReplyTransport {
    fn send<'a>(&'a self, to: &'a str, subject: &'a str, body: &'a str) -> ReplyTransportFuture<'a> {
        Box::pin(async move {
            self.sent
                .lock()
                .unwrap()
                .push((to.to_owned(), subject.to_owned(), body.to_owned()));

            if self.should_fail {
                Err(ReplyTransportError)
            } else {
                Ok(Some("provider-message-42".to_owned()))
            }
        })
    }
}

async fn create_feedback_reply(
    project_id: u64,
    consent: bool,
    email: Option<&'static str>,
) -> laravel::Result<FeedbackReply> {
    let reply_consent_at = if consent { Some(laravel::now()) } else { None };
    let feedback = create!(Feedback {
        project_id,
        message: "Please improve this workflow.",
        email,
        reply_consent_at,
        status: "new",
    })
    .await?;

    create!(FeedbackReply {
        feedback_id: feedback.id,
        idempotency_key: "delivery-test-key",
        to_email: "visitor@example.com",
        subject: "Re: Please improve this workflow.",
        body: "Thanks for the suggestion.",
        status: "queued",
    })
    .await
}

#[laravel::test]
async fn reply_delivery_records_provider_success_and_is_idempotent(app: Application) -> laravel::Result<()> {
    let project = app::models::Project::factory().create().await?;
    let reply = create_feedback_reply(project.id, true, Some("visitor@example.com")).await?;
    let transport = Arc::new(StubReplyTransport::new(false));
    let mailer = app.swap(FeedbackReplyMailer::new(transport.clone()));

    mailer.deliver_reply(reply.id).await?;
    mailer.deliver_reply(reply.id).await?;

    app.assert_database_has(
        "feedback_replies",
        json!({
            "id": reply.id,
            "status": "sent",
            "provider_message_id": "provider-message-42",
            "failure_detail": null,
        }),
    )
    .await;
    assert_eq!(transport.sent.lock().unwrap().len(), 1);
    assert_eq!(
        transport.sent.lock().unwrap()[0],
        (
            "visitor@example.com".to_owned(),
            "Re: Please improve this workflow.".to_owned(),
            "Thanks for the suggestion.".to_owned(),
        ),
    );

    Ok(())
}

#[laravel::test]
async fn concurrent_reply_delivery_jobs_send_only_once(app: Application) -> laravel::Result<()> {
    let project = app::models::Project::factory().create().await?;
    let reply = create_feedback_reply(project.id, true, Some("visitor@example.com")).await?;
    let transport = Arc::new(StubReplyTransport::new(false));
    let mailer = app.swap(FeedbackReplyMailer::new(transport.clone()));

    let (first, second) = tokio::join!(mailer.deliver_reply(reply.id), mailer.deliver_reply(reply.id));
    first?;
    second?;

    assert_eq!(transport.sent.lock().unwrap().len(), 1);

    Ok(())
}

#[laravel::test]
async fn reply_delivery_can_recover_from_either_pre_send_read_failure(app: Application) -> laravel::Result<()> {
    let project = app::models::Project::factory().create().await?;
    let transport = Arc::new(StubReplyTransport::new(false));
    let mailer = app.swap(FeedbackReplyMailer::new(transport.clone()));

    for (index, table) in ["feedback_replies", "feedbacks"].into_iter().enumerate() {
        let reply = create_feedback_reply(project.id, true, Some("visitor@example.com")).await?;
        let fail_read = AtomicBool::new(true);
        db::default_connection()?.before_executing(move |query| {
            if query.read
                && query
                    .sql
                    .split_whitespace()
                    .any(|token| token.trim_matches(['"', '`']) == table)
                && fail_read.swap(false, Ordering::Relaxed)
            {
                return Err(laravel::abort(500));
            }
            Ok(())
        });

        assert!(mailer.deliver_reply(reply.id).await.is_err());
        assert_eq!(transport.sent.lock().unwrap().len(), index);
        let pending = FeedbackReply::find_or_fail(reply.id).await?;
        assert_eq!(pending.status, "queued");
        assert!(pending.delivery_started_at.is_none());

        mailer.deliver_reply(reply.id).await?;
        assert_eq!(transport.sent.lock().unwrap().len(), index + 1);
        assert_eq!(FeedbackReply::find_or_fail(reply.id).await?.status, "sent");
    }

    Ok(())
}

#[laravel::test]
async fn configured_reply_mailer_uses_the_configured_sender(app: Application) -> laravel::Result<()> {
    let project = app::models::Project::factory().create().await?;
    let reply = create_feedback_reply(project.id, true, Some("visitor@example.com")).await?;
    let mail = laravel::mail::fake();

    FeedbackReplyMailer::configured().deliver_reply(reply.id).await?;

    mail.assert_sent_where::<laravel::mail::Message>(|sent| {
        sent.has_to("visitor@example.com")
            && sent.subject() == "Re: Please improve this workflow."
            && sent.text() == Some("Thanks for the suggestion.")
            && sent.from().email() == "feedback@example.test"
            && sent.from().name() == Some("Feedback Test")
    });
    app.assert_database_has(
        "feedback_replies",
        json!({
            "id": reply.id,
            "status": "sent",
            "provider_message_id": null,
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn reply_delivery_records_a_safe_provider_failure_without_retrying(app: Application) -> laravel::Result<()> {
    let project = app::models::Project::factory().create().await?;
    let reply = create_feedback_reply(project.id, true, Some("visitor@example.com")).await?;
    let transport = Arc::new(StubReplyTransport::new(true));
    let mailer = app.swap(FeedbackReplyMailer::new(transport.clone()));

    mailer.deliver_reply(reply.id).await?;
    mailer.deliver_reply(reply.id).await?;

    app.assert_database_has(
        "feedback_replies",
        json!({
            "id": reply.id,
            "status": "failed",
            "provider_message_id": null,
            "failure_detail": "The configured email provider could not deliver this reply.",
        }),
    )
    .await;
    assert_eq!(transport.sent.lock().unwrap().len(), 1);

    Ok(())
}

#[laravel::test]
async fn reply_delivery_rechecks_visitor_consent_before_sending(app: Application) -> laravel::Result<()> {
    let project = app::models::Project::factory().create().await?;
    let reply = create_feedback_reply(project.id, false, Some("visitor@example.com")).await?;
    let transport = Arc::new(StubReplyTransport::new(false));
    let mailer = app.swap(FeedbackReplyMailer::new(transport.clone()));

    mailer.deliver_reply(reply.id).await?;

    app.assert_database_has(
        "feedback_replies",
        json!({
            "id": reply.id,
            "status": "failed",
            "failure_detail": "Reply authorization is no longer available.",
        }),
    )
    .await;
    assert!(transport.sent.lock().unwrap().is_empty());

    Ok(())
}
