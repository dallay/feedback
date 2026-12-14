use laravel::testing::MakesHttpRequests;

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
