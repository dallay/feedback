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
            "status": "new",
        }),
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
