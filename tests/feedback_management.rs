use app::models::{Feedback, Project, User};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn create_feedback(project_id: u64, message: &'static str, status: &'static str) -> laravel::Result<Feedback> {
    create!(Feedback {
        project_id,
        message,
        email: None,
        status,
    })
    .await
}

#[laravel::test]
async fn owner_can_set_each_supported_feedback_status(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let project = Project::factory().create().await?;
    let feedback = create_feedback(project.id, "Please add dark mode.", "new").await?;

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

    Ok(())
}

#[laravel::test]
async fn owner_cannot_set_an_unsupported_status(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let project = Project::factory().create().await?;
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
async fn guest_cannot_change_feedback_status(app: Application) -> laravel::Result<()> {
    let project = Project::factory().create().await?;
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
    let owner = User::factory().create().await?;
    let project_a = Project::factory().create().await?;
    let project_b = Project::factory().create().await?;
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
    let owner = User::factory().create().await?;
    let project = Project::factory().create().await?;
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
