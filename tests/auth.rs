use app::models::User;
use laravel::testing::prelude::*;

#[laravel::test]
async fn dashboard_requires_owner_login(app: Application) {
    app.get("/dashboard").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn authenticated_owner_can_open_dashboard(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;

    app.get("/dashboard").acting_as(&owner).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn owner_can_sign_in_with_valid_credentials(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;

    app.post("/login")
        .from("/login")
        .form([("email", owner.email.as_str()), ("password", "password")])
        .await
        .assert_redirect_to("/dashboard");

    Ok(())
}

#[laravel::test]
async fn public_signup_is_not_exposed(app: Application) {
    app.get("/signup").await.assert_not_found();
    app.post("/signup").await.assert_not_found();
    app.get("/register").await.assert_not_found();
    app.post("/register").await.assert_not_found();
}

#[laravel::test]
async fn database_seeder_does_not_create_default_owner(app: Application) -> laravel::Result<()> {
    app::seeders::database().await?;

    app.assert_database_missing("users", json!({ "email": "test@example.com" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn app_install_metadata_preserves_the_login_gate(app: Application) {
    app.get("/login")
        .await
        .assert_ok()
        .assert_see("href=\"/manifest.webmanifest\"")
        .assert_see("href=\"/favicon.svg\"")
        .assert_see("href=\"/brand/apple-touch-icon.png\"");

    app.get("/manifest.webmanifest")
        .await
        .assert_ok()
        .assert_header_contains("content-type", "application/manifest+json");

    for path in [
        "/brand/app-icon-192.png",
        "/brand/app-icon-512.png",
        "/brand/apple-touch-icon.png",
    ] {
        app.get(path)
            .await
            .assert_ok()
            .assert_header("content-type", "image/png");
    }
    app.get("/dashboard").await.assert_redirect_to("/login");
}
