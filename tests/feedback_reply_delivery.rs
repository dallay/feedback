use std::sync::{Arc, Mutex};

use app::models::{Feedback, FeedbackReply};
use app::services::{FeedbackReplyMailer, ReplyTransport, ReplyTransportError, ReplyTransportFuture};
use laravel::db::{self, values};
use laravel::model::{create, update};
use laravel::queue::Queueable;
use laravel::testing::prelude::*;
use laravel::time::{Dates, ToSpan};

struct StubReplyTransport {
    should_fail: bool,
    transient_failures_remaining: Mutex<usize>,
    sent: Mutex<Vec<(String, String, String)>>,
}

impl StubReplyTransport {
    fn new(should_fail: bool) -> Self {
        Self {
            should_fail,
            transient_failures_remaining: Mutex::new(0),
            sent: Mutex::new(Vec::new()),
        }
    }

    fn with_transient_failures(failures: usize) -> Self {
        Self {
            should_fail: false,
            transient_failures_remaining: Mutex::new(failures),
            sent: Mutex::new(Vec::new()),
        }
    }
}

impl ReplyTransport for StubReplyTransport {
    fn send<'a>(&'a self, to: &'a str, subject: &'a str, body: &'a str) -> ReplyTransportFuture<'a> {
        Box::pin(async move {
            let connection = db::default_connection().expect("test database");
            if connection.driver() == db::Driver::Postgres {
                let active = connection
                    .query("SELECT coalesce(current_setting('app.workspace_id', true), '')")
                    .use_write_connection()
                    .scalar::<String>()
                    .await
                    .expect("read scope from the writer");
                assert_eq!(
                    active.as_deref(),
                    Some(""),
                    "transport runs outside the workspace transaction"
                );
            }
            self.sent
                .lock()
                .unwrap()
                .push((to.to_owned(), subject.to_owned(), body.to_owned()));

            let transient_failure = {
                let mut remaining = self.transient_failures_remaining.lock().unwrap();
                if *remaining > 0 {
                    *remaining -= 1;
                    true
                } else {
                    false
                }
            };

            if self.should_fail || transient_failure {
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
        delivery_attempts: 0,
    })
    .await
}

#[laravel::test]
async fn reply_delivery_records_provider_success_and_is_idempotent(app: Application) -> laravel::Result<()> {
    // PostgreSQL persists only microseconds, while the originating clock can carry nanoseconds.
    app.travel_to(
        "2026-12-13T14:00:00.123456789Z"
            .parse::<laravel::time::Timestamp>()
            .unwrap(),
    );
    let project = app::testing::legacy_project().await?;
    let reply = create_feedback_reply(project.id, true, Some("visitor@example.com")).await?;
    let transport = Arc::new(StubReplyTransport::new(false));
    let mailer = app.swap(FeedbackReplyMailer::new(transport.clone()));

    let connection = db::default_connection()?;
    if connection.driver() == db::Driver::Postgres {
        connection
            .query("CREATE SEQUENCE reply_claim_rehearsal_attempt")
            .statement()
            .await?;
        connection
            .query(
                r"
            CREATE FUNCTION check_reply_delivery_workspace() RETURNS trigger LANGUAGE plpgsql AS $$
            BEGIN
                IF NULLIF(current_setting('app.workspace_id', true), '') IS DISTINCT FROM (
                    SELECT projects.workspace_id::text FROM feedbacks
                    JOIN projects ON projects.id = feedbacks.project_id WHERE feedbacks.id = NEW.feedback_id
                ) THEN
                    RAISE EXCEPTION 'reply write used the wrong transaction workspace';
                END IF;
                IF OLD.delivery_attempts = 0 AND NEW.delivery_attempts = 1 THEN
                    IF nextval('reply_claim_rehearsal_attempt') = 1 THEN
                        RAISE EXCEPTION 'synthetic serialization failure' USING ERRCODE = '40001';
                    END IF;
                END IF;
                RETURN NEW;
            END $$;
        ",
            )
            .statement()
            .await?;
        connection
            .query(
                "
            CREATE TRIGGER check_reply_workspace_context BEFORE UPDATE ON feedback_replies
            FOR EACH ROW EXECUTE FUNCTION check_reply_delivery_workspace();
        ",
            )
            .statement()
            .await?;
    }

    mailer.deliver_reply(reply.id, project.workspace_id).await?;
    mailer.deliver_reply(reply.id, project.workspace_id).await?;
    if connection.driver() == db::Driver::Postgres {
        let attempts = connection
            .query("SELECT last_value FROM reply_claim_rehearsal_attempt")
            .scalar::<i64>()
            .await?;
        assert_eq!(attempts, Some(2));
        let active = connection
            .query("SELECT coalesce(current_setting('app.workspace_id', true), '')")
            .scalar::<String>()
            .await?;
        assert_eq!(active.as_deref(), Some(""));
    }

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
    let project = app::testing::legacy_project().await?;
    let reply = create_feedback_reply(project.id, true, Some("visitor@example.com")).await?;
    let transport = Arc::new(StubReplyTransport::new(false));
    let mailer = app.swap(FeedbackReplyMailer::new(transport.clone()));

    let (first, second) = tokio::join!(
        mailer.deliver_reply(reply.id, project.workspace_id),
        mailer.deliver_reply(reply.id, project.workspace_id)
    );
    first?;
    second?;

    assert_eq!(transport.sent.lock().unwrap().len(), 1);

    Ok(())
}

#[laravel::test]
async fn reply_delivery_does_not_repeat_an_unconfirmed_attempt_after_lease_expiry(
    app: Application,
) -> laravel::Result<()> {
    let project = app::testing::legacy_project().await?;
    let mut reply = create_feedback_reply(project.id, true, Some("visitor@example.com")).await?;
    update!(reply {
        delivery_started_at: Some(laravel::now().minus(10.minutes())),
        delivery_attempts: 1
    })
    .await?;
    let transport = Arc::new(StubReplyTransport::new(false));
    let mailer = app.swap(FeedbackReplyMailer::new(transport.clone()));

    mailer.deliver_reply(reply.id, project.workspace_id).await?;

    app.assert_database_has("feedback_replies", json!({ "id": reply.id, "status": "failed" }))
        .await;
    assert!(transport.sent.lock().unwrap().is_empty());

    Ok(())
}

#[laravel::test]
async fn configured_reply_mailer_uses_the_configured_sender(app: Application) -> laravel::Result<()> {
    let project = app::testing::legacy_project().await?;
    let reply = create_feedback_reply(project.id, true, Some("visitor@example.com")).await?;
    let mail = laravel::mail::fake();

    FeedbackReplyMailer::configured()
        .deliver_reply(reply.id, project.workspace_id)
        .await?;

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
async fn provider_failure_records_terminal_failure_without_resending(app: Application) -> laravel::Result<()> {
    let project = app::testing::legacy_project().await?;
    let reply = create_feedback_reply(project.id, true, Some("visitor@example.com")).await?;
    let transport = Arc::new(StubReplyTransport::new(true));
    let mailer = app.swap(FeedbackReplyMailer::new(transport.clone()));

    mailer.deliver_reply(reply.id, project.workspace_id).await?;
    mailer.deliver_reply(reply.id, project.workspace_id).await?;

    app.assert_database_has(
        "feedback_replies",
        json!({
            "id": reply.id,
            "status": "failed",
            "provider_message_id": null,
            "failure_detail": "The configured email provider could not confirm delivery.",
        }),
    )
    .await;
    assert_eq!(transport.sent.lock().unwrap().len(), 1);

    Ok(())
}

#[laravel::test]
async fn potentially_transient_provider_failure_is_not_retried_without_idempotency(
    app: Application,
) -> laravel::Result<()> {
    let project = app::testing::legacy_project().await?;
    let reply = create_feedback_reply(project.id, true, Some("visitor@example.com")).await?;
    let transport = Arc::new(StubReplyTransport::with_transient_failures(1));
    let mailer = app.swap(FeedbackReplyMailer::new(transport.clone()));

    mailer.deliver_reply(reply.id, project.workspace_id).await?;

    app.assert_database_has(
        "feedback_replies",
        json!({
            "id": reply.id,
            "status": "failed",
            "delivery_attempts": 1,
            "failure_detail": "The configured email provider could not confirm delivery.",
        }),
    )
    .await;
    assert_eq!(transport.sent.lock().unwrap().len(), 1);

    Ok(())
}

#[laravel::test]
async fn reply_delivery_rechecks_visitor_consent_before_sending(app: Application) -> laravel::Result<()> {
    let project = app::testing::legacy_project().await?;
    let reply = create_feedback_reply(project.id, false, Some("visitor@example.com")).await?;
    let transport = Arc::new(StubReplyTransport::new(false));
    let mailer = app.swap(FeedbackReplyMailer::new(transport.clone()));

    mailer.deliver_reply(reply.id, project.workspace_id).await?;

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

#[laravel::test]
async fn reply_jobs_cannot_cross_workspaces_and_old_jobs_are_legacy_only(app: Application) -> laravel::Result<()> {
    let north = app::testing::legacy_project().await?;
    let south_id = db::table("workspaces")
        .insert_get_id(values! { slug: "south", name: "South" }, "id")
        .await? as u64;
    let south = create!(app::models::Project {
        name: "South project",
        workspace_id: Some(south_id)
    })
    .await?;
    let north_reply = create_feedback_reply(north.id, true, Some("visitor@example.com")).await?;
    let south_reply = create_feedback_reply(south.id, true, Some("visitor@example.com")).await?;
    let transport = Arc::new(StubReplyTransport::new(false));
    let mailer = app.swap(FeedbackReplyMailer::new(transport.clone()));

    mailer.deliver_reply(south_reply.id, north.workspace_id).await?;
    let old_south = app::jobs::SendFeedbackReply::__restore(json!({ "feedback_reply_id": south_reply.id })).await?;
    assert_eq!(old_south.workspace_id, None);
    mailer
        .deliver_reply(old_south.feedback_reply_id, old_south.workspace_id)
        .await?;

    app.assert_database_has(
        "feedback_replies",
        json!({
            "id": south_reply.id, "status": "queued", "delivery_attempts": 0
        }),
    )
    .await;
    assert!(transport.sent.lock().unwrap().is_empty());

    let old_north = app::jobs::SendFeedbackReply::__restore(json!({ "feedback_reply_id": north_reply.id })).await?;
    mailer
        .deliver_reply(old_north.feedback_reply_id, old_north.workspace_id)
        .await?;
    mailer.deliver_reply(south_reply.id, Some(south_id)).await?;
    app.assert_database_has("feedback_replies", json!({ "id": north_reply.id, "status": "sent" }))
        .await;
    app.assert_database_has("feedback_replies", json!({ "id": south_reply.id, "status": "sent" }))
        .await;
    assert_eq!(transport.sent.lock().unwrap().len(), 2);

    Ok(())
}

#[laravel::test]
async fn reply_queue_jobs_run_under_restricted_postgres_role(app: Application) -> laravel::Result<()> {
    use app::jobs::SendFeedbackReply;
    use laravel::db::col;

    let connection = db::default_connection()?;
    if connection.driver() != db::Driver::Postgres {
        return Ok(());
    }

    let north = app::testing::legacy_project().await?;
    let south_id = db::table("workspaces")
        .insert_get_id(values! { slug: "south", name: "South" }, "id")
        .await? as u64;
    let south = create!(app::models::Project {
        name: "South project",
        workspace_id: Some(south_id)
    })
    .await?;
    let north_reply = create_feedback_reply(north.id, true, Some("visitor@example.com")).await?;
    let south_reply = create_feedback_reply(south.id, true, Some("visitor@example.com")).await?;
    let withheld_reply = create_feedback_reply(south.id, false, Some("visitor@example.com")).await?;
    for (reply, workspace_id) in [
        (&north_reply, north.workspace_id.expect("legacy workspace")),
        (&south_reply, south_id),
        (&withheld_reply, south_id),
    ] {
        db::table("feedbacks")
            .filter(col("id").eq(reply.feedback_id))
            .update(values! { workspace_id: workspace_id })
            .await?;
        db::table("feedback_replies")
            .filter(col("id").eq(reply.id))
            .update(values! { workspace_id: workspace_id })
            .await?;
    }
    let transport = Arc::new(StubReplyTransport::new(false));
    let _mailer = app.swap(FeedbackReplyMailer::new(transport.clone()));

    assert_eq!(db::table("feedback_replies").count().await?, 3);
    connection
        .query(include_str!("fixtures/reply_worker_role.sql"))
        .unprepared()
        .await?;
    let role = connection.query("SELECT current_user::text").scalar::<String>().await?;
    assert_eq!(role.as_deref(), Some("feedback_reply_worker_test"));

    // Dispatches use the inline test queue and enter the actual job handler.
    SendFeedbackReply {
        feedback_reply_id: south_reply.id,
        workspace_id: north.workspace_id,
    }
    .dispatch()
    .await?;
    SendFeedbackReply::__restore(json!({ "feedback_reply_id": south_reply.id }))
        .await?
        .dispatch()
        .await?;
    SendFeedbackReply {
        feedback_reply_id: withheld_reply.id,
        workspace_id: Some(south_id),
    }
    .dispatch()
    .await?;
    assert!(transport.sent.lock().unwrap().is_empty());

    SendFeedbackReply::__restore(json!({ "feedback_reply_id": north_reply.id }))
        .await?
        .dispatch()
        .await?;
    assert_eq!(transport.sent.lock().unwrap().len(), 1);
    for _ in 0..2 {
        SendFeedbackReply {
            feedback_reply_id: south_reply.id,
            workspace_id: Some(south_id),
        }
        .dispatch()
        .await?;
    }
    assert_eq!(transport.sent.lock().unwrap().len(), 2);

    let active = connection
        .query("SELECT coalesce(current_setting('app.workspace_id', true), '')")
        .scalar::<String>()
        .await?;
    assert_eq!(active.as_deref(), Some(""));
    for table in ["projects", "feedbacks", "feedback_replies"] {
        assert_eq!(db::table(table).count().await?, 0, "unscoped read from {table}");
    }

    connection.query("RESET ROLE").unprepared().await?;
    for reply in [&north_reply, &south_reply] {
        app.assert_database_has(
            "feedback_replies",
            json!({ "id": reply.id, "status": "sent", "delivery_attempts": 1, "provider_message_id": "provider-message-42" }),
        )
        .await;
    }
    app.assert_database_has(
        "feedback_replies",
        json!({ "id": withheld_reply.id, "status": "failed", "delivery_attempts": 0 }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn reply_delivery_skips_archived_workspace(app: Application) -> laravel::Result<()> {
    let project = app::testing::legacy_project().await?;
    let reply = create_feedback_reply(project.id, true, Some("visitor@example.com")).await?;
    let transport = Arc::new(StubReplyTransport::new(false));
    let mailer = app.swap(FeedbackReplyMailer::new(transport.clone()));
    db::default_connection()?
        .query("UPDATE workspaces SET archived_at = 100 WHERE slug = 'legacy'")
        .statement()
        .await?;

    mailer.deliver_reply(reply.id, project.workspace_id).await?;
    assert!(transport.sent.lock().unwrap().is_empty());
    app.assert_database_has("feedback_replies", json!({ "id": reply.id, "delivery_attempts": 0 }))
        .await;
    Ok(())
}
