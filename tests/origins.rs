use app::models::ProjectOrigin;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn owner_can_allow_an_exact_website_origin(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let project_path = format!("/projects/{}", project.id);

    app.post(format!("{project_path}/origins"))
        .acting_as(&owner)
        .from(&project_path)
        .form([("origin", "https://customer.example")])
        .await
        .assert_redirect();

    app.assert_database_has(
        "project_origins",
        json!({
            "project_id": project.id,
            "workspace_id": project.workspace_id,
            "origin": "https://customer.example",
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn owner_cannot_allow_a_website_url_with_a_path(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let project_path = format!("/projects/{}", project.id);

    app.post(format!("{project_path}/origins"))
        .acting_as(&owner)
        .from(&project_path)
        .form([("origin", "https://customer.example/shop")])
        .await
        .assert_redirect_back_with_errors(&["origin"]);

    app.assert_database_missing(
        "project_origins",
        json!({
            "project_id": project.id,
            "origin": "https://customer.example/shop",
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn owner_cannot_allow_noncanonical_or_non_http_origins(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let project_path = format!("/projects/{}", project.id);

    for origin in [
        "https://customer.example/",
        "https://customer.example?campaign=summer",
        "https://user@customer.example",
        "https://customer.example:443",
        "ftp://customer.example",
        "https://*.customer.example",
    ] {
        app.post(format!("{project_path}/origins"))
            .acting_as(&owner)
            .from(&project_path)
            .form([("origin", origin)])
            .await
            .assert_redirect_back_with_errors(&["origin"]);
    }

    app.assert_database_missing("project_origins", json!({ "project_id": project.id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn owner_can_remove_an_origin_from_its_project(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let origin = create!(ProjectOrigin {
        project_id: project.id,
        origin: "https://customer.example",
    })
    .await?;
    let other_project = app::testing::legacy_project().await?;
    let other_origin = create!(ProjectOrigin {
        project_id: project.id,
        origin: "https://another-customer.example",
    })
    .await?;
    let project_path = format!("/projects/{}", project.id);
    let other_project_path = format!("/projects/{}", other_project.id);

    app.delete(format!("{project_path}/origins/{}", origin.id))
        .acting_as(&owner)
        .from(&project_path)
        .await
        .assert_redirect();

    app.assert_database_missing("project_origins", json!({ "id": origin.id }))
        .await;

    app.delete(format!("/projects/{}/origins/{}", other_project.id, other_origin.id))
        .acting_as(&owner)
        .from(&other_project_path)
        .await
        .assert_not_found();

    app.assert_database_has("project_origins", json!({ "id": other_origin.id }))
        .await;

    Ok(())
}
