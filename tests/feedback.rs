use app::models::{Project, ProjectOrigin};
use laravel::model::create;
use laravel::testing::prelude::*;

const ALLOWED_ORIGIN: &str = "https://customer.example";

async fn project_with_allowed_origin() -> laravel::Result<Project> {
    let project = app::testing::legacy_project().await?;
    create!(ProjectOrigin {
        project_id: project.id,
        origin: ALLOWED_ORIGIN,
    })
    .await?;

    Ok(project)
}

#[laravel::test]
async fn allowed_anonymous_submission_is_saved_for_its_project(app: Application) -> laravel::Result<()> {
    let project = project_with_allowed_origin().await?;

    app.post(format!("/api/feedback/{}", project.id))
        .header("origin", ALLOWED_ORIGIN)
        .json(json!({ "message": "Please add dark mode.", "email": "" }))
        .await
        .assert_created()
        .assert_header("access-control-allow-origin", ALLOWED_ORIGIN);

    app.assert_database_has(
        "feedbacks",
        json!({
            "project_id": project.id,
            "message": "Please add dark mode.",
            "email": null,
            "category": null,
            "reply_consent_at": null,
            "reproduction_path": null,
            "reproduction_app_version": null,
            "reproduction_viewport_width": null,
            "reproduction_viewport_height": null,
            "status": "new",
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn bug_submission_persists_optional_reproduction_context(app: Application) -> laravel::Result<()> {
    let project = project_with_allowed_origin().await?;

    app.post(format!("/api/feedback/{}", project.id))
        .header("origin", ALLOWED_ORIGIN)
        .json(json!({
            "message": "The account page fails to load.",
            "category": "bug",
            "reproduction_context": {
                "page_path": "/account/:accountId/settings",
                "app_version": "2.4.1-beta.2",
                "viewport": { "width": 1200, "height": 800 },
            },
        }))
        .await
        .assert_created();

    app.assert_database_has(
        "feedbacks",
        json!({
            "project_id": project.id,
            "message": "The account page fails to load.",
            "reproduction_path": "/account/:accountId/settings",
            "reproduction_app_version": "2.4.1-beta.2",
            "reproduction_viewport_width": 1200,
            "reproduction_viewport_height": 800,
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn reproduction_context_rejects_unsafe_or_unbounded_values(app: Application) -> laravel::Result<()> {
    let invalid_contexts = [
        json!({
            "page_path": "/account?token=secret",
            "app_version": "2.4.1",
            "viewport": { "width": 1200, "height": 800 },
        }),
        json!({
            "page_path": "/users/123",
            "app_version": "2.4.1",
            "viewport": { "width": 1200, "height": 800 },
        }),
        json!({
            "page_path": format!("/{}", "a".repeat(512)),
            "app_version": "2.4.1",
            "viewport": { "width": 1200, "height": 800 },
        }),
        json!({
            "page_path": "/account",
            "app_version": "2.4.1",
            "viewport": { "width": 1234, "height": 800 },
        }),
        json!({
            "page_path": "/account",
            "app_version": "2.4.1",
            "viewport": { "width": 12_000, "height": 800 },
        }),
        json!({
            "page_path": "/account",
            "app_version": "v".repeat(65),
            "viewport": { "width": 1200, "height": 800 },
        }),
    ];

    for (index, reproduction_context) in invalid_contexts.into_iter().enumerate() {
        let project = project_with_allowed_origin().await?;
        let path = format!("/api/feedback/{}", project.id);
        let message = format!("Invalid reproduction context {index}");
        app.post(&path)
            .header("origin", ALLOWED_ORIGIN)
            .json(json!({
                "message": message,
                "category": "bug",
                "reproduction_context": reproduction_context,
            }))
            .await
            .assert_status(422);

        app.assert_database_missing("feedbacks", json!({ "message": message }))
            .await;
    }

    let project = project_with_allowed_origin().await?;
    let path = format!("/api/feedback/{}", project.id);
    app.post(&path)
        .header("origin", ALLOWED_ORIGIN)
        .json(json!({
            "message": "Context is only available for bug reports",
            "category": "feature",
            "reproduction_context": {
                "page_path": "/account/settings",
                "app_version": null,
                "viewport": { "width": 1200, "height": 800 },
            },
        }))
        .await
        .assert_status(422);
    app.assert_database_missing(
        "feedbacks",
        json!({ "message": "Context is only available for bug reports" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn reply_opt_in_is_recorded_separately_from_an_email_address(app: Application) -> laravel::Result<()> {
    let project = project_with_allowed_origin().await?;
    let path = format!("/api/feedback/{}", project.id);

    app.post(&path)
        .header("origin", ALLOWED_ORIGIN)
        .json(json!({ "message": "No reply requested", "email": "visitor@example.com" }))
        .await
        .assert_created();

    app.assert_database_has(
        "feedbacks",
        json!({
            "project_id": project.id,
            "message": "No reply requested",
            "email": "visitor@example.com",
            "reply_consent_at": null,
        }),
    )
    .await;

    app.post(&path)
        .header("origin", ALLOWED_ORIGIN)
        .json(json!({
            "message": "Reply requested",
            "email": "opted-in@example.com",
            "reply_consent": true,
        }))
        .await
        .assert_created();

    app.assert_database_missing(
        "feedbacks",
        json!({
            "project_id": project.id,
            "message": "Reply requested",
            "email": "opted-in@example.com",
            "reply_consent_at": null,
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn reply_opt_in_requires_a_valid_email_address(app: Application) -> laravel::Result<()> {
    let project = project_with_allowed_origin().await?;
    let path = format!("/api/feedback/{}", project.id);

    for (message, submission) in [
        (
            "Missing email",
            json!({ "message": "Missing email", "reply_consent": true }),
        ),
        (
            "Invalid email",
            json!({
                "message": "Invalid email",
                "email": "not-an-email",
                "reply_consent": true,
            }),
        ),
    ] {
        app.post(&path)
            .header("origin", ALLOWED_ORIGIN)
            .json(submission)
            .await
            .assert_status(422);

        app.assert_database_missing("feedbacks", json!({ "project_id": project.id, "message": message }))
            .await;
    }

    Ok(())
}

#[laravel::test]
async fn supported_feedback_categories_are_saved(app: Application) -> laravel::Result<()> {
    let project = project_with_allowed_origin().await?;

    for category in ["bug", "feature", "question", "praise"] {
        let message = format!("Feedback category: {category}");
        app.post(format!("/api/feedback/{}", project.id))
            .header("origin", ALLOWED_ORIGIN)
            .json(json!({ "message": message, "category": category }))
            .await
            .assert_created();

        app.assert_database_has(
            "feedbacks",
            json!({
                "project_id": project.id,
                "message": message,
                "category": category,
            }),
        )
        .await;
    }

    Ok(())
}

#[laravel::test]
async fn explicit_null_feedback_category_is_accepted_as_uncategorized(app: Application) -> laravel::Result<()> {
    let project = project_with_allowed_origin().await?;

    app.post(format!("/api/feedback/{}", project.id))
        .header("origin", ALLOWED_ORIGIN)
        .json(json!({ "message": "Legacy null category", "category": null }))
        .await
        .assert_created();

    app.assert_database_has(
        "feedbacks",
        json!({
            "project_id": project.id,
            "message": "Legacy null category",
            "category": null,
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn unsupported_feedback_categories_are_rejected_without_saving(app: Application) -> laravel::Result<()> {
    let project = project_with_allowed_origin().await?;
    let path = format!("/api/feedback/{}", project.id);

    for (index, category) in ["", "other"].into_iter().enumerate() {
        let message = format!("Invalid category {index}");
        app.post(&path)
            .header("origin", ALLOWED_ORIGIN)
            .json(json!({ "message": message, "category": category }))
            .await
            .assert_status(422);

        app.assert_database_missing("feedbacks", json!({ "message": message }))
            .await;
    }

    Ok(())
}

#[laravel::test]
async fn missing_or_disallowed_origin_is_rejected_without_cors_access(app: Application) -> laravel::Result<()> {
    let project = project_with_allowed_origin().await?;

    app.post(format!("/api/feedback/{}", project.id))
        .json(json!({ "message": "Missing origin" }))
        .await
        .assert_status(403)
        .assert_header_missing("access-control-allow-origin");

    app.post(format!("/api/feedback/{}", project.id))
        .header("origin", "https://other.example")
        .json(json!({ "message": "Disallowed origin" }))
        .await
        .assert_status(403)
        .assert_header_missing("access-control-allow-origin");

    for origin in [
        "https://customer.example.attacker.invalid",
        "https://customer.example:8443",
        "http://customer.example",
    ] {
        app.post(format!("/api/feedback/{}", project.id))
            .header("origin", origin)
            .json(json!({ "message": "Wrong origin" }))
            .await
            .assert_status(403)
            .assert_header_missing("access-control-allow-origin");
    }

    app.assert_database_missing("feedbacks", json!({ "project_id": project.id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn blank_oversized_messages_and_invalid_emails_are_rejected(app: Application) -> laravel::Result<()> {
    let project = project_with_allowed_origin().await?;
    let path = format!("/api/feedback/{}", project.id);

    app.post(&path)
        .header("origin", ALLOWED_ORIGIN)
        .json(json!({ "message": "   " }))
        .await
        .assert_status(422)
        .assert_header("access-control-allow-origin", ALLOWED_ORIGIN);

    app.post(&path)
        .header("origin", ALLOWED_ORIGIN)
        .json(json!({ "message": "x".repeat(2001) }))
        .await
        .assert_status(422);

    app.post(&path)
        .header("origin", ALLOWED_ORIGIN)
        .json(json!({ "message": "Valid message", "email": "not-an-email" }))
        .await
        .assert_status(422);

    app.post(&path)
        .header("origin", ALLOWED_ORIGIN)
        .json(json!({ "message": "Valid message", "email": format!("{}@example.com", "a".repeat(250)) }))
        .await
        .assert_status(422);

    app.assert_database_missing("feedbacks", json!({ "project_id": project.id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn submissions_are_rate_limited_per_project_and_client(app: Application) -> laravel::Result<()> {
    let project = project_with_allowed_origin().await?;
    let path = format!("/api/feedback/{}", project.id);

    for index in 0..5 {
        app.post(&path)
            .header("origin", ALLOWED_ORIGIN)
            .json(json!({ "message": format!("Submission {index}") }))
            .await
            .assert_created();
    }

    app.post(&path)
        .header("origin", ALLOWED_ORIGIN)
        .json(json!({ "message": "Submission 5" }))
        .await
        .assert_status(429);

    app.assert_database_missing("feedbacks", json!({ "message": "Submission 5" }))
        .await;

    Ok(())
}

#[tokio::test]
async fn submissions_have_an_aggregate_project_cap() -> laravel::Result<()> {
    let app = app::testing::configure()
        .with_env("WIDGET_FEEDBACK_PROJECT_HOURLY_LIMIT", "2")
        .create();
    app.scope(async || {
        let project = project_with_allowed_origin().await?;
        let path = format!("/api/feedback/{}", project.id);

        for index in 0..2 {
            app.post(&path)
                .header("origin", ALLOWED_ORIGIN)
                .json(json!({ "message": format!("Aggregate {index}") }))
                .await
                .assert_created();
        }

        // The per-IP allowance (5/minute) is not exhausted; the aggregate
        // per-project cap is what rejects this one.
        app.post(&path)
            .header("origin", ALLOWED_ORIGIN)
            .json(json!({ "message": "Aggregate overflow" }))
            .await
            .assert_status(429);

        app.assert_database_missing("feedbacks", json!({ "message": "Aggregate overflow" }))
            .await;

        Ok(())
    })
    .await
}

#[tokio::test]
async fn per_ip_rejections_do_not_consume_the_aggregate_project_quota() -> laravel::Result<()> {
    // One aggregate slot beyond the per-IP allowance of five a minute.
    let app = app::testing::configure()
        .with_env("WIDGET_FEEDBACK_PROJECT_HOURLY_LIMIT", "6")
        .create();
    app.scope(async || {
        app.travel_to("2026-12-29T12:00:00Z".parse::<laravel::time::Timestamp>().unwrap());
        let project = project_with_allowed_origin().await?;
        let path = format!("/api/feedback/{}", project.id);

        for index in 0..5 {
            app.post(&path)
                .header("origin", ALLOWED_ORIGIN)
                .json(json!({ "message": format!("Accepted {index}") }))
                .await
                .assert_created();
        }

        // Rejected by the per-IP limit; none of these may spend the last
        // aggregate slot, or one client could exhaust the project's hour.
        for index in 0..3 {
            app.post(&path)
                .header("origin", ALLOWED_ORIGIN)
                .json(json!({ "message": format!("Per-IP overflow {index}") }))
                .await
                .assert_status(429);
        }

        // A minute later the per-IP bucket has refilled while the hourly
        // aggregate bucket has not: the remaining aggregate slot is usable.
        app.travel_to("2026-12-29T12:01:01Z".parse::<laravel::time::Timestamp>().unwrap());
        app.post(&path)
            .header("origin", ALLOWED_ORIGIN)
            .json(json!({ "message": "Last aggregate slot" }))
            .await
            .assert_created();

        Ok(())
    })
    .await
}

#[laravel::test]
async fn rate_limits_are_isolated_between_projects(app: Application) -> laravel::Result<()> {
    let project_a = project_with_allowed_origin().await?;
    let project_b = project_with_allowed_origin().await?;
    let path_a = format!("/api/feedback/{}", project_a.id);
    let path_b = format!("/api/feedback/{}", project_b.id);

    for index in 0..5 {
        app.post(&path_a)
            .header("origin", ALLOWED_ORIGIN)
            .json(json!({ "message": format!("Project A submission {index}") }))
            .await
            .assert_created();
    }

    app.post(&path_a)
        .header("origin", ALLOWED_ORIGIN)
        .json(json!({ "message": "Project A overflow" }))
        .await
        .assert_status(429);

    app.post(&path_b)
        .header("origin", ALLOWED_ORIGIN)
        .json(json!({ "message": "Project B remains available" }))
        .await
        .assert_created();

    app.assert_database_has(
        "feedbacks",
        json!({
            "project_id": project_b.id,
            "message": "Project B remains available",
        }),
    )
    .await;

    Ok(())
}
