use app::models::{Project, ProjectOrigin};
use laravel::http::Method;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn widget_allows_framing_only_from_saved_origins(app: Application) -> laravel::Result<()> {
    let project = Project::factory().create().await?;
    create!(ProjectOrigin {
        project_id: project.id,
        origin: "https://customer.example",
    })
    .await?;

    app.get(format!("/embed/{}", project.id))
        .await
        .assert_ok()
        .assert_header_contains("content-security-policy", "frame-ancestors https://customer.example")
        .assert_header_missing("x-frame-options")
        .assert_header("x-content-type-options", "nosniff");

    Ok(())
}

#[laravel::test]
async fn widget_with_no_allowed_origins_cannot_be_framed(app: Application) -> laravel::Result<()> {
    let project = Project::factory().create().await?;

    app.get(format!("/embed/{}", project.id))
        .await
        .assert_ok()
        .assert_header_contains("content-security-policy", "frame-ancestors 'none'")
        .assert_header_missing("x-frame-options");

    Ok(())
}

#[laravel::test]
async fn preflight_returns_cors_only_for_an_exact_allowed_origin(app: Application) -> laravel::Result<()> {
    let project = Project::factory().create().await?;
    create!(ProjectOrigin {
        project_id: project.id,
        origin: "https://customer.example",
    })
    .await?;
    let path = format!("/api/feedback/{}", project.id);

    app.request(Method::OPTIONS, &path)
        .header("origin", "https://customer.example")
        .header("access-control-request-method", "POST")
        .await
        .assert_no_content()
        .assert_header("access-control-allow-origin", "https://customer.example")
        .assert_header_contains("access-control-allow-methods", "POST");

    app.request(Method::OPTIONS, &path)
        .header("origin", "https://customer.example.attacker.invalid")
        .header("access-control-request-method", "POST")
        .await
        .assert_status(403)
        .assert_header_missing("access-control-allow-origin");

    app.request(Method::OPTIONS, &path)
        .header("access-control-request-method", "POST")
        .await
        .assert_status(403)
        .assert_header_missing("access-control-allow-origin");

    Ok(())
}

#[laravel::test]
async fn loader_script_is_served_as_javascript(app: Application) {
    app.get("/feedback-loader.js")
        .await
        .assert_ok()
        .assert_header("content-type", "text/javascript; charset=utf-8")
        .assert_see("feedback:submit");
}

#[laravel::test]
async fn unmatched_routes_keep_default_security_headers(app: Application) {
    app.get("/missing-route")
        .await
        .assert_not_found()
        .assert_header("x-frame-options", "SAMEORIGIN")
        .assert_header("x-content-type-options", "nosniff");
}
