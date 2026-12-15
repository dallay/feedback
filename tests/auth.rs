use laravel::testing::prelude::*;

fn session_cookie_name(response: &laravel::testing::TestResponse) -> String {
    response
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|cookie| cookie.to_str().ok())
        .find_map(|cookie| {
            let (name, _) = cookie.split_once('=')?;
            name.to_ascii_lowercase().contains("session").then(|| name.to_owned())
        })
        .expect("the response should set a session cookie")
}

#[laravel::test]
async fn dashboard_requires_owner_login(app: Application) {
    app.get("/dashboard").await.assert_redirect_to("/login");
}

#[laravel::test]
async fn authenticated_owner_can_open_dashboard(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;

    app.get("/dashboard").acting_as(&owner).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn owner_can_sign_in_with_valid_credentials(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;

    app.post("/login")
        .from("/login")
        .form([("email", owner.email.as_str()), ("password", "password")])
        .await
        .assert_redirect_to("/dashboard");

    Ok(())
}

#[laravel::test]
async fn failed_login_attempts_are_limited_per_guest_ip(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;

    app.freeze_time();
    for _ in 0..5 {
        app.post("/login")
            .from("/login")
            .form([("email", owner.email.as_str()), ("password", "wrong-password")])
            .await
            .assert_redirect_to("/login");
    }

    app.post("/login")
        .from("/login")
        .form([("email", "unknown@example.com"), ("password", "wrong-password")])
        .await
        .assert_status(429);

    app.get("/dashboard").await.assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn login_rotates_the_pre_authentication_session(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let login_page = app.get("/login").await;
    let session_cookie = session_cookie_name(&login_page);
    assert!(login_page.cookie(&session_cookie).is_some());

    app.post("/login")
        .with_cookies_from(&login_page)
        .from("/login")
        .form([("email", owner.email.as_str()), ("password", "password")])
        .await
        .assert_redirect_to("/dashboard");

    app.get("/dashboard")
        .with_cookies_from(&login_page)
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn cross_site_login_and_logout_are_rejected_and_session_cookie_is_restricted(
    app: Application,
) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let login_page = app.get("/login").await;
    let session_cookie = session_cookie_name(&login_page);
    let cookie_header = login_page
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|cookie| cookie.to_str().ok())
        .find(|cookie| cookie.starts_with(&format!("{session_cookie}=")))
        .expect("the login page should set the session cookie");
    let cookie_attributes = cookie_header.to_ascii_lowercase();
    assert!(
        cookie_attributes
            .split(';')
            .any(|attribute| attribute.trim() == "httponly")
    );
    assert!(
        cookie_attributes
            .split(';')
            .any(|attribute| attribute.trim() == "samesite=lax")
    );

    app.post("/login")
        .with_cookies_from(&login_page)
        .header("sec-fetch-site", "cross-site")
        .from("/login")
        .form([("email", owner.email.as_str()), ("password", "password")])
        .await
        .assert_forbidden();

    let login_response = app
        .post("/login")
        .with_cookies_from(&login_page)
        .from("/login")
        .form([("email", owner.email.as_str()), ("password", "password")])
        .await;
    login_response.assert_redirect_to("/dashboard");

    app.post("/logout")
        .with_cookies_from(&login_response)
        .header("sec-fetch-site", "cross-site")
        .from("/dashboard")
        .await
        .assert_forbidden();

    app.get("/dashboard")
        .with_cookies_from(&login_response)
        .await
        .assert_ok();

    Ok(())
}

#[laravel::test]
async fn session_cookie_is_secure_when_the_flag_is_enabled() {
    let app = app::testing::configure()
        .with_env("SESSION_SECURE_COOKIE", "true")
        .create();
    app.scope(async || {
        let response = app.get("/login").await;
        let name = session_cookie_name(&response);
        let attributes = response
            .headers()
            .get_all("set-cookie")
            .iter()
            .filter_map(|cookie| cookie.to_str().ok())
            .find(|cookie| cookie.starts_with(&format!("{name}=")))
            .expect("expected the session cookie");
        assert!(
            attributes
                .split(';')
                .skip(1)
                .any(|attribute| attribute.trim().eq_ignore_ascii_case("secure"))
        );
    })
    .await;
}

#[laravel::test]
async fn logout_invalidates_the_authenticated_session(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let login_response = app
        .post("/login")
        .from("/login")
        .form([("email", owner.email.as_str()), ("password", "password")])
        .await;
    login_response.assert_redirect_to("/dashboard");
    let session_cookie = session_cookie_name(&login_response);
    assert!(login_response.cookie(&session_cookie).is_some());

    app.post("/logout")
        .with_cookies_from(&login_response)
        .from("/dashboard")
        .await
        .assert_redirect_to("/login");

    app.get("/dashboard")
        .with_cookies_from(&login_response)
        .await
        .assert_redirect_to("/login");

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

#[laravel::test]
async fn impeccable_live_script_is_not_injected_outside_local_environment() {
    let app = app::testing::configure()
        .with_env("IMPECCABLE_LIVE_TOKEN", "test-live-token")
        .create();
    app.scope(async || {
        app.get("/login")
            .await
            .assert_ok()
            .assert_dont_see_html("impeccable-live-start")
            .assert_dont_see_html("localhost:8400/live.js")
            .assert_dont_see_html("test-live-token");
    })
    .await;
}

#[laravel::test]
async fn impeccable_live_script_is_injected_in_local_environment() {
    let app = app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "local"),
            ("APP_DEBUG", "true"),
            ("SESSION_DRIVER", "memory"),
            ("CACHE_STORE", "memory"),
            ("FEATURE_STORE", "memory"),
            ("INERTIA_SSR", "false"),
            ("IMPECCABLE_LIVE_TOKEN", "test-live-token"),
        ])
        .create();
    app.scope(async || {
        app.get("/login")
            .await
            .assert_ok()
            .assert_see_html("impeccable-live-start")
            .assert_see_html("localhost:8400/live.js?token=test-live-token");
    })
    .await;
}
