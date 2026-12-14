use laravel::testing::{MakesHttpRequests, prelude::*};

const HOSTED: &str = "https://margindrop.profiletailors.com";
const IMAGE: &str = "/brand/margindrop-app-og-v1.png";

fn hosted() -> Application {
    app::testing::configure()
        .with_env("APP_URL", HOSTED)
        .with_env("WORKSPACE_INVITATIONS_ENABLED", "true")
        .create()
}

#[tokio::test]
async fn the_public_app_and_login_serve_the_social_card_without_javascript() {
    let app = hosted();
    for path in ["/", "/login"] {
        let response = app
            .get(format!("{path}?utm_source=synthetic"))
            .header("x-forwarded-host", "irrelevant.example")
            .await;
        response
            .assert_ok()
            .assert_see_html(&format!(r#"property="og:url" content="{HOSTED}{path}""#))
            .assert_see_html(&format!(r#"property="og:image" content="{HOSTED}{IMAGE}""#))
            .assert_see_html(r#"name="twitter:card" content="summary_large_image""#)
            .assert_dont_see_html(r#"property="og:url" content="https://irrelevant.example"#);
    }
    app.get(IMAGE)
        .await
        .assert_ok()
        .assert_header("content-type", "image/png");
}

#[tokio::test]
async fn invitation_errors_and_self_hosted_sites_do_not_advertise_the_hosted_card() {
    let app = hosted();
    for path in ["/invitations/accept", "/not-a-public-page"] {
        let html = app.get(path).await.text();
        assert!(html.contains(r#"name="robots" content="noindex, nofollow""#), "{path}");
        assert!(!html.contains(r#"property="og:image""#), "{path}");
    }

    let self_hosted = app::testing::configure()
        .with_env("APP_URL", "https://self-hosted.example")
        .create();
    self_hosted
        .get("/login")
        .await
        .assert_ok()
        .assert_dont_see_html(r#"property="og:image""#);
}

#[tokio::test]
async fn a_signed_in_dashboard_has_no_share_metadata() -> laravel::Result<()> {
    let app = hosted();
    let owner = app.scope(async || app::testing::legacy_owner().await).await?;
    app.get("/dashboard")
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_see_html(r#"name="robots" content="noindex, nofollow""#)
        .assert_dont_see_html(r#"property="og:image""#)
        .assert_dont_see_html(r#"property="og:url""#);
    Ok(())
}
