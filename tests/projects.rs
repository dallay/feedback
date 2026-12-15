use app::models::{Feedback, Project, ProjectOrigin};
use laravel::model::create;
use laravel::testing::prelude::*;

const ALLOWED_ORIGIN: &str = "https://customer.example";

async fn create_project_with_allowed_origin() -> laravel::Result<Project> {
    let project = app::testing::legacy_project().await?;
    create!(ProjectOrigin {
        project_id: project.id,
        origin: ALLOWED_ORIGIN,
    })
    .await?;

    Ok(project)
}

async fn submit_feedback(app: &Application, project_id: u64, message: &str, category: &str) -> laravel::Result<()> {
    app.post(format!("/api/feedback/{project_id}"))
        .header("origin", ALLOWED_ORIGIN)
        .json(json!({ "message": message, "category": category }))
        .await
        .assert_created();

    Ok(())
}

#[laravel::test]
async fn project_list_requires_owner_login(app: Application) {
    app.get("/projects").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn authenticated_owner_can_list_projects(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;

    app.get("/projects").acting_as(&owner).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn authenticated_owner_can_create_a_project(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;

    app.post("/projects")
        .acting_as(&owner)
        .from("/projects")
        .form([("name", "Product site"), ("origin", ALLOWED_ORIGIN)])
        .await
        .assert_redirect_to(format!(
            "/projects/{}?tab=installation",
            Project::first_where(Project::name.eq("Product site"))
                .await?
                .expect("project was created")
                .id
        ));

    app.assert_database_has("projects", json!({ "name": "Product site" }))
        .await;
    app.assert_database_has("project_origins", json!({ "origin": ALLOWED_ORIGIN }))
        .await;

    Ok(())
}

#[laravel::test]
async fn project_creation_rejects_an_origin_with_a_path_without_partial_data(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;

    app.post("/projects")
        .acting_as(&owner)
        .from("/projects")
        .form([("name", "Invalid project"), ("origin", "https://customer.example/shop")])
        .await
        .assert_redirect_back_with_errors(&["origin"]);

    app.assert_database_missing("projects", json!({ "name": "Invalid project" }))
        .await;
    app.assert_database_missing("project_origins", json!({ "origin": "https://customer.example/shop" }))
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
    let owner = app::testing::legacy_owner().await?;
    let selected_project = app::testing::legacy_project().await?;
    let other_project = app::testing::legacy_project().await?;
    create!(ProjectOrigin {
        project_id: selected_project.id,
        origin: ALLOWED_ORIGIN,
    })
    .await?;
    let selected_feedback = create!(Feedback {
        project_id: selected_project.id,
        message: "Selected project message",
        category: None,
        email: None,
        status: "new",
    })
    .await?;
    create!(Feedback {
        project_id: other_project.id,
        message: "Other project message",
        category: None,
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
        .missing("messages.1")
        .equals("origins.0.origin", ALLOWED_ORIGIN)
        .equals("origins.0.last_seen_at", serde_json::Value::Null)
        .equals("hasFeedback", true);

    Ok(())
}

#[laravel::test]
async fn first_feedback_state_is_independent_of_active_filters(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    create!(ProjectOrigin {
        project_id: project.id,
        origin: ALLOWED_ORIGIN,
    })
    .await?;
    let project_path = format!("/projects/{}?search=no-match", project.id);

    app.get(&project_path)
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Projects/Show")
        .equals("hasFeedback", false)
        .equals("pagination.total", 0);

    create!(Feedback {
        project_id: project.id,
        message: "Stored feedback",
        category: None,
        email: None,
        status: "new",
    })
    .await?;

    app.get(&project_path)
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Projects/Show")
        .equals("hasFeedback", true)
        .equals("pagination.total", 0);

    Ok(())
}

#[laravel::test]
async fn project_feedback_filters_combine_category_and_status_without_leaking_other_projects(
    app: Application,
) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let selected_project = create_project_with_allowed_origin().await?;
    let other_project = create_project_with_allowed_origin().await?;
    submit_feedback(&app, selected_project.id, "Selected bug", "bug").await?;
    submit_feedback(&app, selected_project.id, "Selected feature", "feature").await?;
    submit_feedback(&app, other_project.id, "Other project bug", "bug").await?;

    app.get(format!("/projects/{}?status=new&category=bug", selected_project.id))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Projects/Show")
        .equals("messages.0.message", "Selected bug")
        .missing("messages.1")
        .equals("selectedStatus", "new")
        .equals("selectedCategory", "bug");

    Ok(())
}

#[laravel::test]
async fn project_feedback_search_combines_with_filters_and_stays_within_the_project(
    app: Application,
) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let selected_project = app::testing::legacy_project().await?;
    let other_project = app::testing::legacy_project().await?;
    let selected_feedback = create!(Feedback {
        project_id: selected_project.id,
        message: "Old report without a category",
        category: None,
        email: Some("project-needle@example.com".to_owned()),
        status: "new",
    })
    .await?;
    create!(Feedback {
        project_id: selected_project.id,
        message: "Old report without the search term",
        category: None,
        email: None,
        status: "new",
    })
    .await?;
    create!(Feedback {
        project_id: selected_project.id,
        message: "Needle in the wrong category",
        category: Some("bug".to_owned()),
        email: None,
        status: "new",
    })
    .await?;
    create!(Feedback {
        project_id: other_project.id,
        message: "Needle in another project",
        category: None,
        email: None,
        status: "new",
    })
    .await?;

    app.get(format!(
        "/projects/{}?search=needle&status=new&category=uncategorized",
        selected_project.id
    ))
    .acting_as(&owner)
    .await
    .assert_inertia()
    .component("Projects/Show")
    .equals("messages.0.id", selected_feedback.id)
    .missing("messages.1")
    .equals("pagination.total", 1)
    .equals("selectedSearch", "needle");

    Ok(())
}

#[laravel::test]
async fn project_feedback_paginates_in_stable_pages_of_twenty_five(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let mut ids = Vec::new();

    for _ in 0..27 {
        ids.push(
            create!(Feedback {
                project_id: project.id,
                message: "Repeated project feedback",
                category: None,
                email: None,
                status: "new",
            })
            .await?
            .id,
        );
    }

    app.get(format!("/projects/{}?page=2", project.id))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .component("Projects/Show")
        .equals("messages.0.id", ids[1])
        .equals("messages.1.id", ids[0])
        .missing("messages.2")
        .equals("pagination.currentPage", 2)
        .equals("pagination.perPage", 25)
        .equals("pagination.total", 27);

    Ok(())
}
