use app::models::{Feedback, FeedbackReply, FeedbackStatusEvent, Project, ProjectOrigin};
use laravel::model::create;
use laravel::testing::prelude::*;

const ALLOWED_ORIGIN: &str = "https://customer.example";

async fn create_feedback(project_id: u64, message: &'static str, status: &'static str) -> laravel::Result<Feedback> {
    create!(Feedback {
        project_id,
        message,
        category: None,
        email: None,
        status,
    })
    .await
}

async fn create_project_with_allowed_origin() -> laravel::Result<Project> {
    let project = app::testing::legacy_project().await?;
    create!(ProjectOrigin {
        project_id: project.id,
        origin: ALLOWED_ORIGIN,
    })
    .await?;

    Ok(project)
}

async fn submit_feedback(
    app: &Application,
    project_id: u64,
    message: &str,
    category: Option<&str>,
) -> laravel::Result<()> {
    let mut payload = json!({ "message": message });
    if let Some(category) = category {
        payload["category"] = json!(category);
    }

    app.post(format!("/api/feedback/{project_id}"))
        .header("origin", ALLOWED_ORIGIN)
        .json(payload)
        .await
        .assert_created();

    Ok(())
}

#[laravel::test]
async fn owner_can_set_each_supported_feedback_status(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let feedback = create_feedback(project.id, "Please add dark mode.", "new").await?;
    let mail = laravel::mail::fake();
    let queue = laravel::queue::fake();

    for status in ["in progress", "resolved", "new"] {
        app.patch(format!("/projects/{}/feedback/{}/status", project.id, feedback.id))
            .acting_as(&owner)
            .from("/dashboard")
            .form([("status", status)])
            .await
            .assert_redirect();

        app.assert_database_has("feedbacks", json!({ "id": feedback.id, "status": status }))
            .await;
    }

    queue.assert_not_pushed::<app::jobs::SendFeedbackReply>();
    mail.assert_not_sent::<laravel::mail::Message>();

    Ok(())
}

#[laravel::test]
async fn concurrent_status_changes_record_the_actual_previous_status(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let feedback = create_feedback(project.id, "Please add dark mode.", "new").await?;
    let detail_path = format!("/projects/{}/feedback/{}/status", project.id, feedback.id);

    let first = async {
        app.patch(&detail_path)
            .acting_as(&owner)
            .from("/dashboard")
            .form([("status", "in progress")])
            .await
    };
    let second = async {
        app.patch(&detail_path)
            .acting_as(&owner)
            .from("/dashboard")
            .form([("status", "resolved")])
            .await
    };
    let (first_response, second_response) = tokio::join!(first, second);
    first_response.assert_redirect();
    second_response.assert_redirect();

    let events = FeedbackStatusEvent::query()
        .filter(FeedbackStatusEvent::feedback_id.eq(feedback.id))
        .order_by(FeedbackStatusEvent::id.asc())
        .get()
        .await?;
    let final_feedback = Feedback::find_or_fail(feedback.id).await?;

    assert_eq!(events.len(), 2);
    assert_eq!(events[0].previous_status, "new");
    assert_eq!(events[1].previous_status, events[0].new_status);
    assert_eq!(events[1].new_status, final_feedback.status);

    Ok(())
}

#[laravel::test]
async fn owner_cannot_set_an_unsupported_status(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let feedback = create_feedback(project.id, "Please add dark mode.", "new").await?;

    app.patch(format!("/projects/{}/feedback/{}/status", project.id, feedback.id))
        .acting_as(&owner)
        .from("/dashboard")
        .form([("status", "closed")])
        .await
        .assert_redirect_back_with_errors(&["status"]);

    app.assert_database_has("feedbacks", json!({ "id": feedback.id, "status": "new" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn status_change_rolls_back_when_history_cannot_be_written(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let feedback = create_feedback(project.id, "Please add dark mode.", "new").await?;

    laravel::db::query!("DROP TABLE feedback_status_events")
        .statement()
        .await?;

    app.patch(format!("/projects/{}/feedback/{}/status", project.id, feedback.id))
        .acting_as(&owner)
        .from("/dashboard")
        .form([("status", "resolved")])
        .await
        .assert_server_error();

    app.assert_database_has("feedbacks", json!({ "id": feedback.id, "status": "new" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn guest_cannot_change_feedback_status(app: Application) -> laravel::Result<()> {
    let project = app::testing::legacy_project().await?;
    let feedback = create_feedback(project.id, "Please add dark mode.", "new").await?;

    app.patch(format!("/projects/{}/feedback/{}/status", project.id, feedback.id))
        .form([("status", "resolved")])
        .await
        .assert_redirect_to("/login");

    app.assert_database_has("feedbacks", json!({ "id": feedback.id, "status": "new" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn project_context_cannot_update_feedback_from_another_project(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project_a = app::testing::legacy_project().await?;
    let project_b = app::testing::legacy_project().await?;
    let feedback = create_feedback(project_a.id, "Project A message", "new").await?;

    let project_b_path = format!("/projects/{}", project_b.id);

    app.patch(format!("/projects/{}/feedback/{}/status", project_b.id, feedback.id))
        .acting_as(&owner)
        .from(&project_b_path)
        .form([("status", "resolved")])
        .await
        .assert_not_found();

    app.assert_database_has("feedbacks", json!({ "id": feedback.id, "status": "new" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn dashboard_filters_feedback_by_status(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let resolved = create_feedback(project.id, "Resolved message", "resolved").await?;
    create_feedback(project.id, "New message", "new").await?;

    app.get("/dashboard?status=resolved")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Dashboard")
        .equals("messages.0.id", resolved.id)
        .missing("messages.1");

    Ok(())
}

#[laravel::test]
async fn dashboard_combines_category_and_status_filters_and_supports_uncategorized(
    app: Application,
) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = create_project_with_allowed_origin().await?;
    submit_feedback(&app, project.id, "Bug resolved", Some("bug")).await?;
    submit_feedback(&app, project.id, "Feature resolved", Some("feature")).await?;
    submit_feedback(&app, project.id, "Bug new", Some("bug")).await?;
    submit_feedback(&app, project.id, "Legacy uncategorized", None).await?;

    let feedback = Feedback::query().get().await?;
    for message in ["Bug resolved", "Feature resolved"] {
        let item = feedback
            .iter()
            .find(|item| item.message == message)
            .expect("feedback should exist");
        app.patch(format!("/projects/{}/feedback/{}/status", project.id, item.id))
            .acting_as(&owner)
            .from("/dashboard")
            .form([("status", "resolved")])
            .await
            .assert_redirect();
    }

    app.get("/dashboard?status=resolved&category=bug")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Dashboard")
        .equals("messages.0.message", "Bug resolved")
        .missing("messages.1")
        .equals("selectedStatus", "resolved")
        .equals("selectedCategory", "bug");

    app.get("/dashboard?status=new&category=uncategorized")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Dashboard")
        .equals("messages.0.message", "Legacy uncategorized")
        .missing("messages.1")
        .equals("selectedStatus", "new")
        .equals("selectedCategory", "uncategorized");

    app.get("/dashboard?status=resolved&category=invalid")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Dashboard")
        .equals("selectedStatus", "resolved")
        .equals("selectedCategory", "all")
        .missing("messages.2");

    Ok(())
}

#[laravel::test]
async fn dashboard_pagination_preserves_filters_and_breaks_timestamp_ties_by_id(
    app: Application,
) -> laravel::Result<()> {
    app.travel_to("2026-12-14T12:00:00Z".parse::<laravel::time::Timestamp>().unwrap());
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let mut ids = Vec::new();
    for _ in 0..26 {
        ids.push(create_feedback(project.id, "Pagination example", "resolved").await?.id);
    }
    create_feedback(project.id, "Pagination example", "new").await?;
    create_feedback(project.id, "Unrelated report", "resolved").await?;

    let first = app
        .get("/dashboard?status=resolved&category=uncategorized&search=Pagination&days=7")
        .acting_as(&owner)
        .await
        .assert_inertia();
    first
        .equals("pagination.total", 26)
        .equals("pagination.perPage", 25)
        .equals("pagination.lastPage", 2)
        .equals("metrics.received", 28)
        .equals("messages.0.id", ids[25])
        .equals("messages.24.id", ids[1]);
    let next = first
        .prop("pagination.nextUrl")
        .and_then(serde_json::Value::as_str)
        .unwrap();
    let base = url::Url::parse("https://test.invalid/").unwrap();
    let next_url = base.join(next).unwrap();
    assert_eq!(next_url.path(), "/dashboard");
    for expected in [
        ("status", "resolved"),
        ("category", "uncategorized"),
        ("search", "Pagination"),
        ("days", "7"),
        ("page", "2"),
    ] {
        assert!(
            next_url
                .query_pairs()
                .any(|(key, value)| (key.as_ref(), value.as_ref()) == expected)
        );
    }
    let next_route = format!("{}?{}", next_url.path(), next_url.query().unwrap());
    app.get(next_route)
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("pagination.currentPage", 2)
        .equals("pagination.total", 26)
        .equals("messages.0.id", ids[0])
        .missing("messages.1");
    Ok(())
}

#[laravel::test]
async fn dashboard_search_combines_with_filters_and_matches_message_or_email(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let message_match = create!(Feedback {
        project_id: project.id,
        message: "Needle in this report",
        category: Some("bug".to_owned()),
        email: None,
        status: "resolved",
    })
    .await?;
    let email_match = create!(Feedback {
        project_id: project.id,
        message: "Checkout feedback",
        category: Some("bug".to_owned()),
        email: Some("needle@example.com".to_owned()),
        status: "resolved",
    })
    .await?;
    create!(Feedback {
        project_id: project.id,
        message: "Report with another search term",
        category: Some("bug".to_owned()),
        email: None,
        status: "resolved",
    })
    .await?;
    create!(Feedback {
        project_id: project.id,
        message: "Needle in another category",
        category: Some("feature".to_owned()),
        email: None,
        status: "resolved",
    })
    .await?;
    create!(Feedback {
        project_id: project.id,
        message: "Needle with another status",
        category: Some("bug".to_owned()),
        email: None,
        status: "new",
    })
    .await?;

    app.get("/dashboard?search=needle&status=resolved&category=bug")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Dashboard")
        .equals("messages.0.id", email_match.id)
        .equals("messages.1.id", message_match.id)
        .missing("messages.2")
        .equals("pagination.total", 2)
        .equals("selectedSearch", "needle");

    Ok(())
}
#[laravel::test]
async fn dashboard_paginates_in_stable_pages_of_twenty_five(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let mut ids = Vec::new();

    for _ in 0..27 {
        ids.push(create_feedback(project.id, "Repeated feedback", "new").await?.id);
    }

    app.get("/dashboard?page=2")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Dashboard")
        .equals("messages.0.id", ids[1])
        .equals("messages.1.id", ids[0])
        .missing("messages.2")
        .equals("pagination.currentPage", 2)
        .equals("pagination.perPage", 25)
        .equals("pagination.total", 27);

    Ok(())
}
#[laravel::test]
async fn dashboard_search_returns_an_empty_page_when_nothing_matches(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    create_feedback(project.id, "Existing report", "new").await?;

    app.get("/dashboard?search=not-found")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Dashboard")
        .missing("messages.0")
        .equals("pagination.total", 0);

    Ok(())
}

#[laravel::test]
async fn dashboard_partial_reload_skips_metrics_while_range_change_refreshes_metrics(
    app: Application,
) -> laravel::Result<()> {
    app.travel_to("2026-12-14T12:00:00Z".parse::<laravel::time::Timestamp>().unwrap());
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let recent_match = create!(Feedback {
        project_id: project.id,
        workspace_id: project.workspace_id,
        message: "Needle resolved bug",
        category: Some("bug".to_owned()),
        email: None,
        status: "resolved",
    })
    .await?;
    create!(Feedback {
        project_id: project.id,
        workspace_id: project.workspace_id,
        message: "Other new feature",
        category: Some("feature".to_owned()),
        email: None,
        status: "new",
    })
    .await?;
    let older_report = create!(Feedback {
        project_id: project.id,
        workspace_id: project.workspace_id,
        message: "Older report outside 7-day window",
        category: Some("bug".to_owned()),
        email: None,
        status: "resolved",
    })
    .await?;
    laravel::db::table("feedbacks")
        .filter(laravel::db::col("id").eq(older_report.id))
        .update(laravel::db::values! {
            created_at: "2026-12-01T10:00:00Z".parse::<laravel::time::Timestamp>().unwrap(),
        })
        .await?;

    let initial = app.get("/dashboard?days=30").acting_as(&owner).await.assert_inertia();
    initial
        .component("Dashboard")
        .equals("metrics.days", 30)
        .equals("metrics.received", 3)
        .equals("pagination.total", 3);
    let version = initial.page().version.as_str();

    // Simulate Dashboard.vue inbox filter partial reload (only excludes `metrics`).
    app.get("/dashboard?days=30&status=resolved&category=bug&search=Needle")
        .acting_as(&owner)
        .header("x-inertia", "true")
        .header("x-inertia-version", version)
        .header("x-inertia-partial-component", "Dashboard")
        .header(
            "x-inertia-partial-data",
            "messages,pagination,selectedStatus,selectedCategory,selectedSearch",
        )
        .await
        .assert_inertia()
        .component("Dashboard")
        .equals("messages.0.id", recent_match.id)
        .missing("messages.1")
        .equals("pagination.total", 1)
        .equals("selectedStatus", "resolved")
        .equals("selectedCategory", "bug")
        .equals("selectedSearch", "Needle")
        .missing("metrics");

    // Simulate Dashboard.vue range change (reloads fresh metrics for the 7-day window).
    app.get("/dashboard?days=7&status=resolved&category=bug&search=Needle")
        .acting_as(&owner)
        .header("x-inertia", "true")
        .header("x-inertia-version", version)
        .await
        .assert_inertia()
        .component("Dashboard")
        .equals("messages.0.id", recent_match.id)
        .equals("pagination.total", 1)
        .equals("metrics.days", 7)
        .equals("metrics.received", 2)
        .equals("metrics.resolved", 1);

    Ok(())
}

#[laravel::test]
async fn guest_cannot_open_feedback_triage_details(app: Application) -> laravel::Result<()> {
    let project = app::testing::legacy_project().await?;
    let feedback = create_feedback(project.id, "Private report", "new").await?;

    app.get(format!("/projects/{}/feedback/{}", project.id, feedback.id))
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn owner_can_add_a_private_note_to_feedback(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let feedback = create_feedback(project.id, "Private report", "new").await?;
    let detail_path = format!("/projects/{}/feedback/{}", project.id, feedback.id);

    app.post(format!("{detail_path}/notes"))
        .acting_as(&owner)
        .from(&detail_path)
        .form([("body", "  Confirmed with the reporter.  ")])
        .await
        .assert_redirect();

    app.assert_database_has(
        "feedback_notes",
        json!({ "feedback_id": feedback.id, "workspace_id": project.workspace_id, "body": "Confirmed with the reporter." }),
    )
    .await;

    app.get(&detail_path)
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Feedback/Show")
        .equals("notes.0.body", "Confirmed with the reporter.");

    Ok(())
}

#[laravel::test]
async fn feedback_triage_requires_the_matching_project_context(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let other_project = app::testing::legacy_project().await?;
    let feedback = create_feedback(project.id, "Project report", "new").await?;

    app.get(format!("/projects/{}/feedback/{}", other_project.id, feedback.id))
        .acting_as(&owner)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn annotations_check_the_target_project_before_applying_or_validating_the_edit(
    app: Application,
) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let unrelated = app::testing::legacy_project().await?;
    let feedback = create_feedback(project.id, "Private report", "new").await?;
    let wrong = format!("/projects/{}/feedback/{}", unrelated.id, feedback.id);

    app.post(format!("{wrong}/notes"))
        .acting_as(&owner)
        .from(&wrong)
        .form([("body", "Do not attach this note.")])
        .await
        .assert_not_found();
    app.patch(format!("{wrong}/issue-link"))
        .acting_as(&owner)
        .from(&wrong)
        .form([("external_issue_url", "https://example.test/not-an-issue")])
        .await
        .assert_not_found();

    app.assert_database_count("feedback_notes", 0).await;
    app.assert_database_has(
        "feedbacks",
        json!({
            "id": feedback.id, "external_issue_url": null
        }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn owner_can_track_feedback_status_changes_in_the_private_timeline(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let feedback = create_feedback(project.id, "A report", "new").await?;
    let detail_path = format!("/projects/{}/feedback/{}", project.id, feedback.id);

    for status in ["in progress", "resolved", "resolved"] {
        app.patch(format!("{detail_path}/status"))
            .acting_as(&owner)
            .from(&detail_path)
            .form([("status", status)])
            .await
            .assert_redirect();
    }

    app.assert_database_count("feedback_status_events", 2).await;
    app.assert_database_count("webhook_deliveries", 0).await;
    app.assert_database_has(
        "feedback_status_events",
        json!({ "feedback_id": feedback.id, "workspace_id": project.workspace_id, "previous_status": "new", "new_status": "in progress" }),
    )
    .await;
    app.assert_database_has(
        "feedback_status_events",
        json!({ "feedback_id": feedback.id, "workspace_id": project.workspace_id, "previous_status": "in progress", "new_status": "resolved" }),
    )
    .await;

    app.get(detail_path)
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Feedback/Show")
        .equals("statusEvents.0.previous_status", "new")
        .equals("statusEvents.1.new_status", "resolved")
        .missing("statusEvents.2");

    Ok(())
}

#[laravel::test]
async fn owner_can_link_existing_github_and_linear_issues(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let feedback = create_feedback(project.id, "A report", "new").await?;
    let detail_path = format!("/projects/{}/feedback/{}", project.id, feedback.id);

    for issue_url in [
        "https://github.com/acme/product/issues/12",
        "https://linear.app/acme/issue/APP-34/add-keyboard-shortcut",
    ] {
        app.patch(format!("{detail_path}/issue-link"))
            .acting_as(&owner)
            .from(&detail_path)
            .form([("external_issue_url", issue_url)])
            .await
            .assert_redirect();
    }

    app.assert_database_has(
        "feedbacks",
        json!({
            "id": feedback.id,
            "external_issue_url": "https://linear.app/acme/issue/APP-34/add-keyboard-shortcut",
        }),
    )
    .await;

    app.get(detail_path)
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Feedback/Show")
        .equals(
            "feedback.external_issue_url",
            "https://linear.app/acme/issue/APP-34/add-keyboard-shortcut",
        );

    Ok(())
}

#[laravel::test]
async fn owner_cannot_link_a_non_issue_url(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let feedback = create_feedback(project.id, "A report", "new").await?;
    let detail_path = format!("/projects/{}/feedback/{}", project.id, feedback.id);

    for issue_url in [
        "https://example.com/acme/product/issues/12",
        "http://github.com/acme/product/issues/12",
        "https://github.com/acme/product/pull/12",
        "https://linear.app/acme/issue/invalid",
    ] {
        app.patch(format!("{detail_path}/issue-link"))
            .acting_as(&owner)
            .from(&detail_path)
            .form([("external_issue_url", issue_url)])
            .await
            .assert_redirect_back_with_errors(&["external_issue_url"]);
    }

    app.assert_database_missing(
        "feedbacks",
        json!({ "id": feedback.id, "external_issue_url": "https://example.com/acme/product/issues/12" }),
    )
    .await;

    Ok(())
}

async fn create_feedback_with_email_and_consent(
    project_id: u64,
    email: Option<&'static str>,
    consent: bool,
) -> laravel::Result<Feedback> {
    let reply_consent_at = if consent { Some(laravel::now()) } else { None };

    create!(Feedback {
        project_id,
        message: "Please improve this workflow.",
        email,
        reply_consent_at,
        status: "new",
    })
    .await
}

#[laravel::test]
async fn guest_cannot_send_feedback_replies(app: Application) -> laravel::Result<()> {
    let project = app::testing::legacy_project().await?;
    let feedback = create_feedback_with_email_and_consent(project.id, Some("visitor@example.com"), true).await?;

    app.post(format!("/projects/{}/feedback/{}/replies", project.id, feedback.id))
        .form([
            ("body", "Thanks for sharing this."),
            ("idempotency_key", "reply-request-guest"),
        ])
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn owner_cannot_reply_when_the_visitor_did_not_opt_in(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let feedback = create_feedback_with_email_and_consent(project.id, Some("visitor@example.com"), false).await?;
    let detail_path = format!("/projects/{}/feedback/{}", project.id, feedback.id);

    app.post(format!("{detail_path}/replies"))
        .acting_as(&owner)
        .from(&detail_path)
        .form([
            ("body", "Thanks for sharing this."),
            ("idempotency_key", "reply-request-no-consent"),
        ])
        .await
        .assert_redirect_back_with_errors(&["email"]);
    app.assert_database_empty("feedback_replies").await;

    Ok(())
}

#[laravel::test]
async fn owner_cannot_reply_without_an_email_even_if_consent_is_recorded(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let feedback = create_feedback_with_email_and_consent(project.id, None, true).await?;
    let detail_path = format!("/projects/{}/feedback/{}", project.id, feedback.id);

    app.post(format!("{detail_path}/replies"))
        .acting_as(&owner)
        .from(&detail_path)
        .form([
            ("body", "Thanks for sharing this."),
            ("idempotency_key", "reply-request-no-email"),
        ])
        .await
        .assert_redirect_back_with_errors(&["email"]);
    app.assert_database_empty("feedback_replies").await;

    Ok(())
}

#[laravel::test]
async fn owner_can_open_a_reply_preview_without_sending_email(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let feedback = create_feedback_with_email_and_consent(project.id, Some("visitor@example.com"), true).await?;
    let mail = laravel::mail::fake();
    let _queue = laravel::queue::fake();

    app.get(format!("/projects/{}/feedback/{}", project.id, feedback.id))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Feedback/Show")
        .equals("canReply", true)
        .equals("feedback.email", "visitor@example.com");

    mail.assert_not_sent::<laravel::mail::Message>();
    app.assert_database_empty("feedback_replies").await;

    Ok(())
}

#[laravel::test]
async fn owner_cannot_preview_a_reply_without_visitor_consent(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let feedback = create_feedback_with_email_and_consent(project.id, Some("visitor@example.com"), false).await?;

    app.get(format!("/projects/{}/feedback/{}", project.id, feedback.id))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Feedback/Show")
        .equals("canReply", false);

    Ok(())
}

#[laravel::test]
async fn reply_submissions_are_throttled_without_charging_workspace_creation() -> laravel::Result<()> {
    const OPERATOR_ID: u64 = 730_002;
    let app = app::testing::configure()
        .with_env("WORKSPACE_CREATOR_USER_ID", OPERATOR_ID.to_string())
        .create();
    app.scope(async || {
        let owner = create!(app::models::User {
            id: OPERATOR_ID,
            name: "Reply operator",
            email: "reply-operator@example.test",
            password: "synthetic-password",
        })
        .await?;
        app.freeze_time();
        let project = app::testing::legacy_project().await?;
        let workspace_id = project.workspace_id.expect("legacy project has a workspace");
        laravel::db::table("workspace_memberships")
            .insert(laravel::db::values! { workspace_id: workspace_id, user_id: owner.id, role: "owner" })
            .await?;
        let mail = laravel::mail::fake();
        let queue = laravel::queue::fake();

        // Distinct feedback items: replies to one item are capped at three,
        // which must not mask the route throttle under test here.
        let mut detail_path = String::new();
        for index in 1..=5 {
            let feedback =
                create_feedback_with_email_and_consent(project.id, Some("visitor@example.com"), true).await?;
            detail_path = format!("/projects/{}/feedback/{}", project.id, feedback.id);
            let key = format!("reply-rate-limit-{index}");
            app.post(format!("{detail_path}/replies"))
                .acting_as(&owner)
                .from(&detail_path)
                .form([("body", "Thanks for sharing this."), ("idempotency_key", key.as_str())])
                .await
                .assert_redirect();
        }

        app.post(format!("{detail_path}/replies"))
            .acting_as(&owner)
            .from(&detail_path)
            .form([
                ("body", "Thanks for sharing this."),
                ("idempotency_key", "reply-rate-limit-6"),
            ])
            .await
            .assert_status(429);

        app.assert_database_count("feedback_replies", 5).await;
        queue.assert_pushed_times::<app::jobs::SendFeedbackReply>(5);
        mail.assert_not_sent::<laravel::mail::Message>();

        app.post("/workspaces")
            .acting_as(&owner)
            .form([("name", "Separate quota"), ("slug", "separate-quota")])
            .await
            .assert_redirect_to("/w/separate-quota/dashboard");

        Ok(())
    })
    .await
}

#[laravel::test]
async fn repeated_reply_requests_with_the_same_key_create_one_reply(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let feedback = create_feedback_with_email_and_consent(project.id, Some("visitor@example.com"), true).await?;
    let detail_path = format!("/projects/{}/feedback/{}", project.id, feedback.id);
    let mail = laravel::mail::fake();
    let queue = laravel::queue::fake();

    for _ in 0..2 {
        app.post(format!("{detail_path}/replies"))
            .acting_as(&owner)
            .from(&detail_path)
            .form([
                ("body", "Thanks for sharing this."),
                ("idempotency_key", "reply-request-idempotent"),
            ])
            .await
            .assert_redirect();
    }

    app.assert_database_count("feedback_replies", 1).await;
    app.assert_database_has(
        "feedback_replies",
        json!({
            "feedback_id": feedback.id,
            "idempotency_key": "reply-request-idempotent",
            "workspace_id": project.workspace_id,
            "subject": "A reply to your feedback / Una respuesta a tu comentario",
            "status": "queued",
        }),
    )
    .await;
    queue.assert_pushed_times::<app::jobs::SendFeedbackReply>(2);
    mail.assert_not_sent::<laravel::mail::Message>();

    Ok(())
}

#[laravel::test]
async fn replies_to_one_feedback_item_are_capped(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let feedback = create_feedback_with_email_and_consent(project.id, Some("visitor@example.com"), true).await?;
    let detail_path = format!("/projects/{}/feedback/{}", project.id, feedback.id);
    let _mail = laravel::mail::fake();
    let _queue = laravel::queue::fake();

    for index in 1..=3 {
        let key = format!("reply-cap-{index}");
        app.post(format!("{detail_path}/replies"))
            .acting_as(&owner)
            .from(&detail_path)
            .form([("body", "Thanks for sharing this."), ("idempotency_key", key.as_str())])
            .await
            .assert_redirect();
    }

    app.post(format!("{detail_path}/replies"))
        .acting_as(&owner)
        .from(&detail_path)
        .form([("body", "One reply too many."), ("idempotency_key", "reply-cap-4")])
        .await
        .assert_redirect_back_with_errors(&["reply_limit"]);

    app.assert_database_count("feedback_replies", 3).await;
    app.assert_database_missing("feedback_replies", json!({ "idempotency_key": "reply-cap-4" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn repeated_request_recovers_dispatch_for_an_existing_queued_reply(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let feedback = create_feedback_with_email_and_consent(project.id, Some("visitor@example.com"), true).await?;
    let detail_path = format!("/projects/{}/feedback/{}", project.id, feedback.id);
    let reply = create!(FeedbackReply {
        feedback_id: feedback.id,
        idempotency_key: "reply-request-dispatch-recovery",
        to_email: "visitor@example.com",
        subject: "Re: Please improve this workflow.",
        body: "Thanks for sharing this.",
        status: "queued",
        delivery_attempts: 0,
    })
    .await?;
    let mail = laravel::mail::fake();
    let queue = laravel::queue::fake();

    app.post(format!("{detail_path}/replies"))
        .acting_as(&owner)
        .from(&detail_path)
        .form([
            ("body", "Thanks for sharing this."),
            ("idempotency_key", "reply-request-dispatch-recovery"),
        ])
        .await
        .assert_redirect();

    app.assert_database_count("feedback_replies", 1).await;
    app.assert_database_has("feedback_replies", json!({ "id": reply.id, "status": "queued" }))
        .await;
    queue.assert_pushed_times::<app::jobs::SendFeedbackReply>(1);
    queue.assert_pushed_where::<app::jobs::SendFeedbackReply>(|job| {
        job.feedback_reply_id == reply.id && job.workspace_id == project.workspace_id
    });
    mail.assert_not_sent::<laravel::mail::Message>();

    Ok(())
}

#[laravel::test]
async fn owner_cannot_reply_to_feedback_from_another_project(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let other_project = app::testing::legacy_project().await?;
    let feedback = create_feedback_with_email_and_consent(project.id, Some("visitor@example.com"), true).await?;

    app.post(format!(
        "/projects/{}/feedback/{}/replies",
        other_project.id, feedback.id
    ))
    .acting_as(&owner)
    .form([
        ("body", "This must not be sent."),
        ("idempotency_key", "cross-project-reply"),
    ])
    .await
    .assert_not_found();
    app.assert_database_empty("feedback_replies").await;

    Ok(())
}

#[laravel::test]
async fn private_feedback_writes_use_the_authorized_transaction_workspace(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let feedback = create_feedback_with_email_and_consent(project.id, Some("visitor@example.com"), true).await?;
    let detail = format!("/projects/{}/feedback/{}", project.id, feedback.id);
    let queue = laravel::queue::fake();
    let mail = laravel::mail::fake();
    let connection = laravel::db::default_connection()?;
    if connection.driver() == laravel::db::Driver::Postgres {
        connection
            .query(
                r"
            CREATE FUNCTION check_triage_workspace() RETURNS trigger LANGUAGE plpgsql AS $$
            DECLARE expected_workspace bigint;
            BEGIN
                IF TG_TABLE_NAME = 'feedbacks' THEN
                    SELECT workspace_id INTO expected_workspace FROM projects WHERE id = NEW.project_id;
                ELSE
                    SELECT projects.workspace_id INTO expected_workspace
                    FROM feedbacks JOIN projects ON projects.id = feedbacks.project_id
                    WHERE feedbacks.id = NEW.feedback_id;
                END IF;
                IF expected_workspace IS NULL OR NULLIF(current_setting('app.workspace_id', true), '')
                    IS DISTINCT FROM expected_workspace::text THEN
                    RAISE EXCEPTION 'private write used the wrong transaction workspace';
                END IF;
                RETURN NEW;
            END $$;
        ",
            )
            .statement()
            .await?;
        for sql in [
            "CREATE TRIGGER triage_scope BEFORE UPDATE ON feedbacks FOR EACH ROW EXECUTE FUNCTION check_triage_workspace()",
            "CREATE TRIGGER triage_scope BEFORE INSERT ON feedback_notes FOR EACH ROW EXECUTE FUNCTION check_triage_workspace()",
            "CREATE TRIGGER triage_scope BEFORE INSERT ON feedback_status_events FOR EACH ROW EXECUTE FUNCTION check_triage_workspace()",
            "CREATE TRIGGER triage_scope BEFORE INSERT ON feedback_replies FOR EACH ROW EXECUTE FUNCTION check_triage_workspace()",
        ] {
            connection.query(sql).statement().await?;
        }
    }

    app.post(format!("{detail}/notes"))
        .acting_as(&owner)
        .from(&detail)
        .form([("body", "Workspace-only note")])
        .await
        .assert_redirect();
    app.patch(format!("{detail}/status"))
        .acting_as(&owner)
        .from(&detail)
        .form([("status", "resolved")])
        .await
        .assert_redirect();
    app.patch(format!("{detail}/issue-link"))
        .acting_as(&owner)
        .from(&detail)
        .form([("external_issue_url", "https://github.com/example/project/issues/42")])
        .await
        .assert_redirect();
    app.post(format!("{detail}/replies"))
        .acting_as(&owner)
        .from(&detail)
        .form([
            ("body", "Thanks for the report"),
            ("idempotency_key", "triage-workspace-test"),
        ])
        .await
        .assert_redirect();

    app.assert_database_has(
        "feedback_notes",
        json!({
            "feedback_id": feedback.id, "workspace_id": project.workspace_id, "body": "Workspace-only note"
        }),
    )
    .await;
    app.assert_database_has(
        "feedback_status_events",
        json!({
            "feedback_id": feedback.id, "workspace_id": project.workspace_id, "new_status": "resolved"
        }),
    )
    .await;
    app.assert_database_has("feedbacks", json!({
        "id": feedback.id, "status": "resolved", "external_issue_url": "https://github.com/example/project/issues/42"
    })).await;
    app.assert_database_has(
        "feedback_replies",
        json!({
            "feedback_id": feedback.id, "workspace_id": project.workspace_id, "status": "queued"
        }),
    )
    .await;
    queue.assert_pushed_times::<app::jobs::SendFeedbackReply>(1);
    queue.assert_pushed_where::<app::jobs::SendFeedbackReply>(|job| job.workspace_id == project.workspace_id);
    mail.assert_not_sent::<laravel::mail::Message>();
    if connection.driver() == laravel::db::Driver::Postgres {
        let active = connection
            .query("SELECT coalesce(current_setting('app.workspace_id', true), '')")
            .use_write_connection()
            .scalar::<String>()
            .await?;
        assert_eq!(active.as_deref(), Some(""));
    }
    Ok(())
}

#[laravel::test]
async fn dashboard_includes_project_names_for_each_message(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let marketing = app::testing::legacy_project().await?;
    let workspace_id = marketing.workspace_id.expect("legacy project has a workspace");
    let docs = create!(Project {
        workspace_id: Some(workspace_id),
        name: "Documentation Site",
    })
    .await?;

    let first = create_feedback(marketing.id, "Homepage banner overlaps navigation", "new").await?;
    let second = create_feedback(docs.id, "API reference search returns 404", "in progress").await?;

    app.get("/dashboard")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Dashboard")
        .equals("messages.0.id", second.id)
        .equals("messages.0.project_name", "Documentation Site")
        .equals("messages.1.id", first.id)
        .equals("messages.1.project_name", marketing.name.as_str())
        .missing("messages.2");

    Ok(())
}
