use app::models::ProjectOrigin;
use laravel::http::Method;
use laravel::model::create;
use laravel::testing::prelude::*;

use sha2::{Digest, Sha256};

const TOKEN: &str = "synthetic-monitoring-token-not-for-production";
const DIGEST_ENV: &str = "MARGINDROP_METRICS_TOKEN_SHA256";

#[tokio::test]
async fn metrics_are_off_by_default() {
    let app = app::testing::configure().with_env(DIGEST_ENV, "").create();
    app.get("/metrics").await.assert_not_found();
}

#[tokio::test]
async fn scrape_requires_a_token_and_exports_only_bounded_labels() {
    let app = app::testing::configure()
        .with_env(DIGEST_ENV, hex::encode(Sha256::digest(TOKEN)))
        .create();

    app.get("/metrics").await.assert_not_found();
    app.get("/metrics")
        .header("authorization", "Bearer wrong")
        .await
        .assert_not_found();
    app.post("/metrics")
        .header("authorization", format!("Bearer {TOKEN}"))
        .await
        .assert_not_found();
    app.get("/up").await.assert_ok();
    app.get("/api/version?secret=private-value").await.assert_ok();
    app.get("/private-path-id-123").await.assert_not_found();

    app.get("/metrics")
        .header("authorization", format!("Bearer {TOKEN}"))
        .await
        .assert_ok()
        .assert_header("cache-control", "no-store")
        .assert_header_contains("content-type", "text/plain")
        .assert_see("margindrop_http_request_duration_seconds_count")
        .assert_see("margindrop_http_request_duration_seconds_bucket")
        .assert_see("route=\"api\"")
        .assert_see("route=\"other\"")
        .assert_see(r#"margindrop_http_request_duration_seconds_count{route="other",status_class="4xx"} 1"#)
        .assert_see(r#"margindrop_http_request_duration_seconds_count{route="api",status_class="2xx"} 1"#)
        .assert_dont_see("private-value")
        .assert_dont_see("private-path-id-123")
        .assert_dont_see(TOKEN);
}

fn configured() -> Application {
    app::testing::configure()
        .with_env(DIGEST_ENV, hex::encode(Sha256::digest(TOKEN)))
        .create()
}

#[laravel::test(app = configured)]
async fn widget_origin_denials_keep_the_same_response_and_bounded_metric_labels(
    app: Application,
) -> laravel::Result<()> {
    let project = app::testing::legacy_project().await?;
    create!(ProjectOrigin {
        project_id: project.id,
        origin: "https://synthetic-allowed.example",
    })
    .await?;

    for path in [
        format!("/api/widget-presence/{}", project.id),
        format!("/api/feedback/{}", project.id),
    ] {
        app.post(&path)
            .await
            .assert_status(403)
            .assert_json(json!({ "error": "Origin not allowed." }))
            .assert_header_missing("access-control-allow-origin");
        app.post(&path)
            .header("origin", "https://synthetic-unregistered.example")
            .await
            .assert_status(403)
            .assert_json(json!({ "error": "Origin not allowed." }))
            .assert_header_missing("access-control-allow-origin");
    }

    app.post("/api/widget-presence/invalid-synthetic-locator")
        .await
        .assert_status(403)
        .assert_json(json!({ "error": "Origin not allowed." }))
        .assert_header_missing("access-control-allow-origin");
    app.post("/api/widget-presence/987654321")
        .header("origin", "https://synthetic-allowed.example")
        .await
        .assert_status(403)
        .assert_json(json!({ "error": "Origin not allowed." }))
        .assert_header_missing("access-control-allow-origin");
    let presence = format!("/api/widget-presence/{}", project.id);
    app.request(Method::OPTIONS, &presence)
        .header("origin", "https://synthetic-allowed.example")
        .header("access-control-request-method", "GET")
        .await
        .assert_status(403)
        .assert_json(json!({ "error": "Preflight request not allowed." }))
        .assert_header_missing("access-control-allow-origin");
    app.post(&presence)
        .header("origin", "https://synthetic-allowed.example")
        .await
        .assert_no_content()
        .assert_header("access-control-allow-origin", "https://synthetic-allowed.example");

    app.get("/metrics")
        .header("authorization", format!("Bearer {TOKEN}"))
        .await
        .assert_ok()
        .assert_see(r#"margindrop_widget_origin_denials_total{reason="missing_origin",route="widget_presence"} 1"#)
        .assert_see(r#"margindrop_widget_origin_denials_total{reason="scope_not_resolved",route="widget_presence"} 2"#)
        .assert_see(
            r#"margindrop_widget_origin_denials_total{reason="invalid_project_locator",route="widget_presence"} 1"#,
        )
        .assert_see(r#"margindrop_widget_origin_denials_total{reason="invalid_preflight",route="widget_presence"} 1"#)
        .assert_see(r#"margindrop_widget_origin_denials_total{reason="missing_origin",route="widget_submit"} 1"#)
        .assert_see(r#"margindrop_widget_origin_denials_total{reason="scope_not_resolved",route="widget_submit"} 1"#)
        .assert_dont_see("987654321")
        .assert_dont_see("invalid-synthetic-locator")
        .assert_dont_see("synthetic-unregistered.example")
        .assert_dont_see("synthetic-allowed.example")
        .assert_dont_see(TOKEN);
    Ok(())
}
