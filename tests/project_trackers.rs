use app::models::{Feedback, User};
use laravel::db::{self, values};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn owner_can_save_update_and_clear_project_tracker_defaults(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let project_path = format!("/projects/{}", project.id);

    app.patch(format!("/projects/{}/trackers", project.id))
        .acting_as(&owner)
        .from(&project_path)
        .form([
            ("github_repository", "acme/web-app"),
            ("linear_workspace", "acme"),
            ("linear_team_key", "ENG"),
        ])
        .await
        .assert_redirect_to(format!("/projects/{}?tab=trackers", project.id));

    app.assert_database_has(
        "projects",
        json!({
            "id": project.id,
            "github_repository": "acme/web-app",
            "linear_workspace": "acme",
            "linear_team_key": "ENG",
        }),
    )
    .await;

    app.patch(format!("/projects/{}/trackers", project.id))
        .acting_as(&owner)
        .from(&project_path)
        .form([
            ("github_repository", "acme/mobile"),
            ("linear_workspace", "acme-mobile"),
            ("linear_team_key", ""),
        ])
        .await
        .assert_redirect_to(format!("/projects/{}?tab=trackers", project.id));

    app.assert_database_has(
        "projects",
        json!({
            "id": project.id,
            "github_repository": "acme/mobile",
            "linear_workspace": "acme-mobile",
            "linear_team_key": null,
        }),
    )
    .await;

    app.patch(format!("/projects/{}/trackers", project.id))
        .acting_as(&owner)
        .from(&project_path)
        .form([
            ("github_repository", "   "),
            ("linear_workspace", ""),
            ("linear_team_key", ""),
        ])
        .await
        .assert_redirect_to(format!("/projects/{}?tab=trackers", project.id));

    app.assert_database_has(
        "projects",
        json!({
            "id": project.id,
            "github_repository": null,
            "linear_workspace": null,
            "linear_team_key": null,
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn guest_and_non_owner_cannot_modify_project_tracker_defaults(app: Application) -> laravel::Result<()> {
    let project = app::testing::legacy_project().await?;
    let project_path = format!("/projects/{}", project.id);

    app.patch(format!("/projects/{}/trackers", project.id))
        .from(&project_path)
        .form([("github_repository", "acme/web-app")])
        .await
        .assert_redirect_to("/login");

    let member = User::factory().create().await?;
    let workspace_id = project.workspace_id.expect("legacy project has workspace");
    db::table("workspace_memberships")
        .insert(values! {
            workspace_id: workspace_id,
            user_id: member.id,
            role: "member",
        })
        .await?;

    app.patch(format!("/projects/{}/trackers", project.id))
        .acting_as(&member)
        .from(&project_path)
        .form([("github_repository", "acme/web-app")])
        .await
        .assert_not_found();

    app.get(format!("/projects/{}", project.id))
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("canManageTrackers", false);

    app.assert_database_has(
        "projects",
        json!({
            "id": project.id,
            "github_repository": null,
            "linear_workspace": null,
            "linear_team_key": null,
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn invalid_project_tracker_defaults_are_rejected(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let project_path = format!("/projects/{}", project.id);

    app.patch(format!("/projects/{}/trackers", project.id))
        .acting_as(&owner)
        .from(&project_path)
        .form([
            ("github_repository", "https://github.com/acme/web-app"),
            ("linear_workspace", "acme?secret=1"),
            ("linear_team_key", "ENG/1"),
        ])
        .await
        .assert_redirect_back_with_errors(&["github_repository", "linear_workspace", "linear_team_key"]);

    app.patch(format!("/projects/{}/trackers", project.id))
        .acting_as(&owner)
        .from(&project_path)
        .form([
            ("github_repository", ""),
            ("linear_workspace", ""),
            ("linear_team_key", "ENG"),
        ])
        .await
        .assert_redirect_back_with_errors(&["linear_workspace"]);

    app.assert_database_has(
        "projects",
        json!({
            "id": project.id,
            "github_repository": null,
            "linear_workspace": null,
            "linear_team_key": null,
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn tracker_validation_cannot_override_a_missing_project(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let missing_path = format!("/projects/{}/trackers", i64::MAX);

    app.patch(missing_path)
        .acting_as(&owner)
        .json(json!({
            "github_repository": "https://invalid",
            "linear_workspace": "bad/slug",
            "linear_team_key": "bad key",
        }))
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn feedback_detail_payload_includes_project_tracker_defaults(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;

    app.patch(format!("/projects/{}/trackers", project.id))
        .acting_as(&owner)
        .form([
            ("github_repository", "acme/web-app"),
            ("linear_workspace", "acme"),
            ("linear_team_key", "ENG"),
        ])
        .await
        .assert_redirect();

    let feedback = create!(Feedback {
        project_id: project.id,
        message: "Discount code clears when switching billing interval",
        category: Some("bug".to_owned()),
        email: Some("maya@acme.test".to_owned()),
        status: "new",
    })
    .await?;

    app.get(format!("/projects/{}/feedback/{}", project.id, feedback.id))
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("projectTrackers.github_repository", "acme/web-app")
        .equals("projectTrackers.linear_workspace", "acme")
        .equals("projectTrackers.linear_team_key", "ENG")
        .equals("canConfigureTrackers", true);

    Ok(())
}
