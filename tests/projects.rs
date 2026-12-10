use app::models::{Feedback, Project, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn project_list_requires_owner_login(app: Application) {
    app.get("/projects").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn authenticated_owner_can_list_projects(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;

    app.get("/projects").acting_as(&owner).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn authenticated_owner_can_create_a_project(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;

    app.post("/projects")
        .acting_as(&owner)
        .from("/projects")
        .form([("name", "Product site")])
        .await
        .assert_redirect();

    app.assert_database_has("projects", json!({ "name": "Product site" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn guest_cannot_create_a_project(app: Application) -> laravel::Result<()> {
    app.post("/projects")
        .from("/projects")
        .form([("name", "Private project")])
        .await
        .assert_redirect_to("/login");

    app.assert_database_missing("projects", json!({ "name": "Private project" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn project_details_show_only_feedback_for_that_project(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let selected_project = Project::factory().create().await?;
    let other_project = Project::factory().create().await?;
    let selected_feedback = create!(Feedback {
        project_id: selected_project.id,
        message: "Selected project message",
        email: None,
        status: "new",
    })
    .await?;
    create!(Feedback {
        project_id: other_project.id,
        message: "Other project message",
        email: None,
        status: "new",
    })
    .await?;

    app.get(format!("/projects/{}", selected_project.id))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Projects/Show")
        .equals("messages.0.id", selected_feedback.id)
        .missing("messages.1");

    Ok(())
}
