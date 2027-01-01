use app::models::{Feedback, User};
use laravel::db::{self, values};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn patch_trackers(
    app: &Application,
    project_id: u64,
    actor: &User,
    github: &str,
    linear_workspace: &str,
    linear_team_key: &str,
) -> laravel::testing::TestResponse {
    let project_path = format!("/projects/{project_id}");
    app.patch(format!("/projects/{project_id}/trackers"))
        .acting_as(actor)
        .from(&project_path)
        .form([
            ("github_repository", github),
            ("linear_workspace", linear_workspace),
            ("linear_team_key", linear_team_key),
        ])
        .await
}

async fn assert_project_trackers(
    app: &Application,
    project_id: u64,
    github: Option<&str>,
    linear_workspace: Option<&str>,
    linear_team_key: Option<&str>,
) {
    app.assert_database_has(
        "projects",
        json!({
            "id": project_id,
            "github_repository": github,
            "linear_workspace": linear_workspace,
            "linear_team_key": linear_team_key,
        }),
    )
    .await;
}

#[laravel::test]
async fn owner_can_save_update_and_clear_project_tracker_defaults(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let trackers_tab = format!("/projects/{}?tab=trackers", project.id);

    patch_trackers(&app, project.id, &owner, "acme/web-app", "acme", "ENG")
        .await
        .assert_redirect_to(&trackers_tab);
    assert_project_trackers(&app, project.id, Some("acme/web-app"), Some("acme"), Some("ENG")).await;

    patch_trackers(&app, project.id, &owner, "acme/mobile", "acme-mobile", "")
        .await
        .assert_redirect_to(&trackers_tab);
    assert_project_trackers(&app, project.id, Some("acme/mobile"), Some("acme-mobile"), None).await;

    patch_trackers(&app, project.id, &owner, "   ", "", "")
        .await
        .assert_redirect_to(&trackers_tab);
    assert_project_trackers(&app, project.id, None, None, None).await;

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

    patch_trackers(&app, project.id, &member, "acme/web-app", "", "")
        .await
        .assert_not_found();

    app.get(format!("/projects/{}", project.id))
        .acting_as(&member)
        .await
        .assert_inertia()
        .equals("canManageTrackers", false);

    assert_project_trackers(&app, project.id, None, None, None).await;

    Ok(())
}

#[laravel::test]
async fn invalid_project_tracker_defaults_are_rejected(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;

    patch_trackers(
        &app,
        project.id,
        &owner,
        "https://github.com/acme/web-app",
        "acme?secret=1",
        "ENG/1",
    )
    .await
    .assert_redirect_back_with_errors(&["github_repository", "linear_workspace", "linear_team_key"]);

    patch_trackers(&app, project.id, &owner, "", "", "ENG")
        .await
        .assert_redirect_back_with_errors(&["linear_workspace"]);

    assert_project_trackers(&app, project.id, None, None, None).await;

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

    patch_trackers(&app, project.id, &owner, "acme/web-app", "acme", "ENG")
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
