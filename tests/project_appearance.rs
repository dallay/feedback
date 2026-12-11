use app::models::{Project, User};
use laravel::testing::prelude::*;

#[laravel::test]
async fn owner_can_save_project_widget_appearance(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let project = Project::factory().create().await?;
    let project_path = format!("/projects/{}", project.id);

    app.patch(format!("/projects/{}/appearance", project.id))
        .acting_as(&owner)
        .from(&project_path)
        .form([
            ("button_label_en", "Tell us"),
            ("button_label_es", "Cuéntanos"),
            ("button_background_color", "#112233"),
            ("button_text_color", "#ffffff"),
            ("button_radius", "8"),
            ("button_position", "top-left"),
            ("panel_background_color", "#eeeeee"),
            ("panel_text_color", "#101010"),
            ("panel_accent_color", "#ff5500"),
            ("panel_width", "420"),
        ])
        .await
        .assert_redirect();

    app.assert_database_has(
        "projects",
        json!({
            "id": project.id,
            "button_label_en": "Tell us",
            "button_label_es": "Cuéntanos",
            "button_background_color": "#112233",
            "button_text_color": "#ffffff",
            "button_radius": "8",
            "button_position": "top-left",
            "panel_background_color": "#eeeeee",
            "panel_text_color": "#101010",
            "panel_accent_color": "#ff5500",
            "panel_width": 420,
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn guest_cannot_save_project_widget_appearance(app: Application) -> laravel::Result<()> {
    let project = Project::factory().create().await?;
    let project_path = format!("/projects/{}", project.id);

    app.patch(format!("/projects/{}/appearance", project.id))
        .from(&project_path)
        .form([("button_label_en", "Tell us")])
        .await
        .assert_redirect_to("/login");

    app.assert_database_has("projects", json!({ "id": project.id, "button_label_en": null }))
        .await;

    Ok(())
}

#[laravel::test]
async fn invalid_project_widget_appearance_is_rejected(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let project = Project::factory().create().await?;
    let project_path = format!("/projects/{}", project.id);
    let long_label = "L".repeat(41);

    app.patch(format!("/projects/{}/appearance", project.id))
        .acting_as(&owner)
        .from(&project_path)
        .form([
            ("button_label_en", long_label.as_str()),
            ("button_label_es", "Cuéntanos"),
            ("button_background_color", "red"),
            ("button_text_color", "#ffffff"),
            ("button_radius", "12"),
            ("button_position", "center"),
            ("panel_background_color", "#eeeeee"),
            ("panel_text_color", "#101010"),
            ("panel_accent_color", "#ff5500"),
            ("panel_width", "600"),
        ])
        .await
        .assert_redirect_back_with_errors(&[
            "button_label_en",
            "button_background_color",
            "button_radius",
            "button_position",
            "panel_width",
        ]);

    app.assert_database_has("projects", json!({ "id": project.id, "button_label_en": null }))
        .await;

    Ok(())
}

#[laravel::test]
async fn owner_can_save_appearance_without_overriding_panel_tokens(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let project = Project::factory().create().await?;

    app.patch(format!("/projects/{}/appearance", project.id))
        .acting_as(&owner)
        .json(json!({
            "button_label_en": "Tell us",
            "button_label_es": null,
            "button_background_color": "#112233",
            "button_text_color": "#ffffff",
            "button_radius": "pill",
            "button_position": "bottom-right",
            "panel_background_color": null,
            "panel_text_color": null,
            "panel_accent_color": null,
            "panel_width": 380,
        }))
        .await
        .assert_redirect();

    app.assert_database_has(
        "projects",
        json!({
            "id": project.id,
            "button_label_en": "Tell us",
            "panel_background_color": null,
            "panel_text_color": null,
            "panel_accent_color": null,
        }),
    )
    .await;

    Ok(())
}
