use app::models::ProjectOrigin;
use laravel::http::Method;
use laravel::model::{create, update};
use laravel::testing::prelude::*;

#[laravel::test]
async fn widget_allows_framing_only_from_saved_origins(app: Application) -> laravel::Result<()> {
    let project = app::testing::legacy_project().await?;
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
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("referrer-policy", "no-referrer")
        .assert_header_contains(
            "content-security-policy-report-only",
            "https://challenges.cloudflare.com",
        )
        .assert_dont_see_html("rel=\"manifest\"");

    Ok(())
}

#[laravel::test]
async fn widget_with_no_allowed_origins_cannot_be_framed(app: Application) -> laravel::Result<()> {
    let project = app::testing::legacy_project().await?;

    app.get(format!("/embed/{}", project.id))
        .await
        .assert_ok()
        .assert_header_contains("content-security-policy", "frame-ancestors 'none'")
        .assert_header_missing("x-frame-options");

    Ok(())
}

#[laravel::test]
async fn origin_trial_header_is_absent_by_default(app: Application) {
    app.get("/login")
        .await
        .assert_ok()
        .assert_header_missing("origin-trial");
}

#[tokio::test]
async fn origin_trial_header_is_optional_and_limited_to_html_responses() {
    let app = app::testing::configure()
        .with_env("WEBMCP_ORIGIN_TRIAL_TOKEN", "synthetic-origin-trial-token")
        .create();

    app.get("/login")
        .await
        .assert_ok()
        .assert_header("origin-trial", "synthetic-origin-trial-token");

    app.post("/api/feedback/1")
        .await
        .assert_status(403)
        .assert_header_missing("origin-trial");
}

#[laravel::test]
async fn widget_exposes_saved_appearance_without_changing_csp(app: Application) -> laravel::Result<()> {
    let mut project = app::testing::legacy_project().await?;
    let button_label_en = Some("Send feedback".to_owned());
    let button_label_es = Some("Enviar comentarios".to_owned());
    let button_background_color = Some("#112233".to_owned());
    let button_text_color = Some("#ffffff".to_owned());
    let button_radius = Some("8".to_owned());
    let button_position = Some("top-left".to_owned());
    let panel_background_color = Some("#eeeeee".to_owned());
    let panel_text_color = Some("#101010".to_owned());
    let panel_accent_color = Some("#ff5500".to_owned());
    let panel_width = Some(420);

    update!(project {
        button_label_en: &button_label_en,
        button_label_es: &button_label_es,
        button_background_color: &button_background_color,
        button_text_color: &button_text_color,
        button_radius: &button_radius,
        button_position: &button_position,
        panel_background_color: &panel_background_color,
        panel_text_color: &panel_text_color,
        panel_accent_color: &panel_accent_color,
        panel_width: &panel_width,
    })
    .await?;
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
        .assert_inertia()
        .component("Widget")
        .equals("appearance.button_label_en", "Send feedback")
        .equals("appearance.button_label_es", "Enviar comentarios")
        .equals("appearance.button_background_color", "#112233")
        .equals("appearance.button_text_color", "#ffffff")
        .equals("appearance.button_radius", "8")
        .equals("appearance.button_position", "top-left")
        .equals("appearance.panel_background_color", "#eeeeee")
        .equals("appearance.panel_text_color", "#101010")
        .equals("appearance.panel_accent_color", "#ff5500")
        .equals("appearance.panel_width", 420);

    Ok(())
}

#[laravel::test]
async fn widget_exposes_null_appearance_for_existing_projects(app: Application) -> laravel::Result<()> {
    let project = app::testing::legacy_project().await?;

    app.get(format!("/embed/{}", project.id))
        .await
        .assert_ok()
        .assert_inertia()
        .component("Widget")
        .equals("appearance.button_label_en", serde_json::Value::Null)
        .equals("appearance.panel_width", serde_json::Value::Null);

    Ok(())
}

#[laravel::test]
async fn preflight_returns_cors_only_for_an_exact_allowed_origin(app: Application) -> laravel::Result<()> {
    let project = app::testing::legacy_project().await?;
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
async fn invalid_widget_origins_do_not_consume_a_shared_ip_quota(app: Application) -> laravel::Result<()> {
    let project = app::testing::legacy_project().await?;
    create!(ProjectOrigin {
        project_id: project.id,
        origin: "https://customer.example",
    })
    .await?;
    app.freeze_time();
    let path = format!("/api/feedback/{}", project.id);

    for _ in 0..61 {
        app.post(&path)
            .header("origin", "https://attacker.example")
            .await
            .assert_status(403);
    }

    app.post(&path)
        .header("origin", "https://customer.example")
        .json(json!({ "message": "Valid feedback after rejected requests." }))
        .await
        .assert_created();

    Ok(())
}

#[laravel::test]
async fn widget_presence_records_only_an_exact_allowed_origin(app: Application) -> laravel::Result<()> {
    let project = app::testing::legacy_project().await?;
    let origin = create!(ProjectOrigin {
        project_id: project.id,
        origin: "https://customer.example",
    })
    .await?;
    let path = format!("/api/widget-presence/{}", project.id);

    app.post(&path)
        .header("origin", "https://customer.example")
        .await
        .assert_no_content()
        .assert_header("access-control-allow-origin", "https://customer.example");

    app.assert_database_has("project_origins", json!({ "id": origin.id }))
        .await;
    app.assert_database_missing("project_origins", json!({ "id": origin.id, "last_seen_at": null }))
        .await;

    app.post(&path)
        .header("origin", "https://attacker.example")
        .await
        .assert_status(403)
        .assert_header_missing("access-control-allow-origin");

    Ok(())
}

#[laravel::test]
async fn widget_presence_has_a_rate_limit_separate_from_feedback_submissions(app: Application) -> laravel::Result<()> {
    let project = app::testing::legacy_project().await?;
    let origin = "https://customer.example";
    create!(ProjectOrigin {
        project_id: project.id,
        origin,
    })
    .await?;

    for _ in 0..5 {
        app.post(format!("/api/feedback/{}", project.id))
            .header("origin", origin)
            .json(json!({ "message": "Rate limit setup", "category": "bug" }))
            .await
            .assert_created();
    }

    app.post(format!("/api/widget-presence/{}", project.id))
        .header("origin", origin)
        .await
        .assert_no_content();

    Ok(())
}

#[laravel::test]
async fn loader_script_is_served_as_javascript(app: Application) {
    let response = app.get("/feedback-loader.js").await;
    response
        .assert_ok()
        .assert_header("content-type", "text/javascript; charset=utf-8")
        .assert_header("cache-control", "public, max-age=300, stale-while-revalidate=600")
        .assert_see("feedback:submit");

    let etag = response.header("etag").map(str::to_owned).unwrap_or_default();
    assert!(etag.starts_with("W/\""), "expected weak etag, got {etag}");

    app.get("/feedback-loader.js")
        .header("if-none-match", etag)
        .await
        .assert_status(304)
        .assert_header("cache-control", "public, max-age=300, stale-while-revalidate=600");

    if let Ok(minified) = std::fs::read_to_string("public/build/feedback-loader.min.js") {
        let source = std::fs::read_to_string("public/feedback-loader.js").unwrap_or_default();
        assert!(
            minified.len() < source.len(),
            "expected minified loader ({}) to be smaller than source ({})",
            minified.len(),
            source.len()
        );
        assert_eq!(response.text(), minified);
    }
}

fn extract_inertia_version(response: &laravel::testing::TestResponse) -> String {
    let html = response.text();
    let raw_json = if let Some(script_pos) = html.find("data-page=\"app\"") {
        let open_end = html[script_pos..]
            .find('>')
            .expect("expected closing > on Inertia script tag")
            + script_pos
            + 1;
        let close_start = html[open_end..]
            .find("</script>")
            .expect("expected closing </script> for Inertia payload")
            + open_end;
        html[open_end..close_start].to_owned()
    } else if let Some(pos) = html.find("data-page=\"") {
        let start = pos + "data-page=\"".len();
        let end = html[start..].find('"').expect("expected closing quote for data-page") + start;
        html[start..end]
            .replace("&quot;", "\"")
            .replace("&#34;", "\"")
            .replace("&#x27;", "'")
            .replace("&#39;", "'")
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&amp;", "&")
    } else {
        panic!("expected Inertia page payload in HTML");
    };
    let page: serde_json::Value = serde_json::from_str(&raw_json).expect("expected valid Inertia JSON");
    page["version"].as_str().unwrap_or_default().to_owned()
}

#[laravel::test(app = with_widget_turnstile)]
async fn embed_returns_no_store_without_etag_for_html_and_inertia_across_sessions(
    app: Application,
) -> laravel::Result<()> {
    let project = app::testing::legacy_project().await?;
    create!(ProjectOrigin {
        project_id: project.id,
        origin: "https://customer.example",
    })
    .await?;

    let path = format!("/embed/{}", project.id);

    for session_flash in ["session-alpha-flash", "session-beta-flash"] {
        let html_response = app
            .get(&path)
            .with_session(json!({ "status": session_flash }))
            .header("if-none-match", "W/\"stale-etag\"")
            .await;

        html_response
            .assert_ok()
            .assert_header("cache-control", "no-store")
            .assert_header_missing("etag")
            .assert_header_contains("content-security-policy", "frame-ancestors https://customer.example")
            .assert_header("x-content-type-options", "nosniff")
            .assert_header_missing("x-frame-options")
            .assert_inertia()
            .component("Widget")
            .equals("projectId", project.id)
            .equals("allowedOrigins", json!(["https://customer.example"]))
            .equals("turnstileSiteKey", "synthetic-public-site")
            .equals("status", serde_json::Value::Null);

        let inertia_version = extract_inertia_version(&html_response);

        let mut inertia_request = app
            .get(&path)
            .with_session(json!({ "status": session_flash }))
            .header("x-inertia", "true")
            .header("if-none-match", "*");
        if !inertia_version.is_empty() {
            inertia_request = inertia_request.header("x-inertia-version", &inertia_version);
        }

        let inertia_response = inertia_request.await;
        inertia_response
            .assert_ok()
            .assert_header("x-inertia", "true")
            .assert_header("cache-control", "no-store")
            .assert_header_missing("etag")
            .assert_header_contains("content-security-policy", "frame-ancestors https://customer.example")
            .assert_header("x-content-type-options", "nosniff")
            .assert_header_missing("x-frame-options");

        let payload: serde_json::Value = serde_json::from_str(&inertia_response.text())?;
        assert_eq!(payload["component"], "Widget");
        assert_eq!(payload["props"]["projectId"], project.id);
        assert_eq!(payload["props"]["allowedOrigins"], json!(["https://customer.example"]));
        assert_eq!(payload["props"]["turnstileSiteKey"], "synthetic-public-site");
        assert_eq!(payload["props"]["status"], serde_json::Value::Null);
    }

    Ok(())
}

#[laravel::test]
async fn embed_immediately_reflects_origin_revocation_with_no_store(app: Application) -> laravel::Result<()> {
    let project = app::testing::legacy_project().await?;
    let primary = create!(ProjectOrigin {
        project_id: project.id,
        origin: "https://customer.example",
    })
    .await?;
    let revoked = create!(ProjectOrigin {
        project_id: project.id,
        origin: "https://revoked.example",
    })
    .await?;

    let path = format!("/embed/{}", project.id);
    let initial = app.get(&path).await;
    initial
        .assert_ok()
        .assert_header("cache-control", "no-store")
        .assert_header_missing("etag")
        .assert_header_contains("content-security-policy", "https://customer.example")
        .assert_header_contains("content-security-policy", "https://revoked.example");
    let inertia_version = extract_inertia_version(&initial);

    revoked.delete().await?;

    let after_partial_revoke = app.get(&path).header("if-none-match", "*").await;
    after_partial_revoke
        .assert_ok()
        .assert_header("cache-control", "no-store")
        .assert_header_missing("etag")
        .assert_header_contains("content-security-policy", "frame-ancestors https://customer.example")
        .assert_inertia()
        .component("Widget")
        .equals("allowedOrigins", json!(["https://customer.example"]));
    let csp = after_partial_revoke
        .header("content-security-policy")
        .unwrap_or_default();
    assert!(
        !csp.contains("https://revoked.example"),
        "revoked origin must be removed from CSP immediately: {csp}"
    );

    let mut inertia_after_revoke = app.get(&path).header("x-inertia", "true").header("if-none-match", "*");
    if !inertia_version.is_empty() {
        inertia_after_revoke = inertia_after_revoke.header("x-inertia-version", &inertia_version);
    }
    let inertia_response = inertia_after_revoke.await;
    inertia_response
        .assert_ok()
        .assert_header("cache-control", "no-store")
        .assert_header_missing("etag");
    let inertia_payload: serde_json::Value = serde_json::from_str(&inertia_response.text())?;
    assert_eq!(
        inertia_payload["props"]["allowedOrigins"],
        json!(["https://customer.example"])
    );

    primary.delete().await?;

    app.get(&path)
        .header("if-none-match", "*")
        .await
        .assert_ok()
        .assert_header("cache-control", "no-store")
        .assert_header_missing("etag")
        .assert_header_contains("content-security-policy", "frame-ancestors 'none'")
        .assert_inertia()
        .component("Widget")
        .equals("allowedOrigins", json!([]));

    Ok(())
}

#[laravel::test]
async fn widget_config_returns_cacheable_public_appearance_and_supports_etag(app: Application) -> laravel::Result<()> {
    let mut project = app::testing::legacy_project().await?;
    let button_label_en = Some("Tell us".to_owned());
    let button_background_color = Some("#112233".to_owned());
    let button_position = Some("top-left".to_owned());
    update!(project {
        button_label_en: &button_label_en,
        button_background_color: &button_background_color,
        button_position: &button_position,
    })
    .await?;

    let path = format!("/api/widget-config/{}", project.id);
    let response = app.get(&path).await;
    response
        .assert_ok()
        .assert_header("access-control-allow-origin", "*")
        .assert_header("cache-control", "public, max-age=60, stale-while-revalidate=300")
        .assert_header("x-content-type-options", "nosniff");

    let body: serde_json::Value = serde_json::from_str(&response.text())?;
    assert_eq!(body["appearance"]["button_label_en"], "Tell us");
    assert_eq!(body["appearance"]["button_background_color"], "#112233");
    assert_eq!(body["appearance"]["button_position"], "top-left");
    assert!(body.get("allowedOrigins").is_none());

    let etag = response.header("etag").map(str::to_owned).unwrap_or_default();
    assert!(etag.starts_with("W/\""), "expected weak etag, got {etag}");

    app.get(&path)
        .header("if-none-match", etag)
        .await
        .assert_status(304)
        .assert_header("access-control-allow-origin", "*")
        .assert_header("cache-control", "public, max-age=60, stale-while-revalidate=300");

    app.get("/api/widget-config/999999").await.assert_status(404);

    Ok(())
}

#[laravel::test]
async fn unmatched_routes_keep_default_security_headers(app: Application) {
    app.get("/missing-route")
        .await
        .assert_not_found()
        .assert_header("x-frame-options", "SAMEORIGIN")
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("referrer-policy", "same-origin")
        .assert_header_contains("permissions-policy", "camera=()")
        .assert_header_contains("content-security-policy-report-only", "default-src 'self'")
        .assert_header_contains("content-security-policy-report-only", "frame-ancestors 'self'");
}

fn with_widget_turnstile() -> Application {
    app::testing::configure()
        .with_env("APP_URL", "https://margindrop.example")
        .with_env("WIDGET_TURNSTILE_SITE_KEY", "synthetic-public-site")
        .with_env("WIDGET_TURNSTILE_SECRET", "synthetic-server-value")
        .create()
}

#[laravel::test(app = with_widget_turnstile)]
async fn rejects_unverified_feedback_without_saving_it(app: Application) -> laravel::Result<()> {
    let project = app::testing::legacy_project().await?;
    create!(ProjectOrigin {
        project_id: project.id,
        origin: "https://customer.example",
    })
    .await?;
    let http = laravel::http::client::fake().prevent_stray_requests();
    app.post(format!("/api/feedback/{}", project.id))
        .header("origin", "https://customer.example")
        .json(json!({ "message": "Missing proof" }))
        .await
        .assert_status(422);
    app.assert_database_missing("feedbacks", json!({ "message": "Missing proof" }))
        .await;
    http.assert_nothing_sent();
    Ok(())
}

#[laravel::test(app = with_widget_turnstile)]
async fn verifies_provider_context_and_stops_reused_proofs(app: Application) -> laravel::Result<()> {
    use laravel::http::client;
    let project = app::testing::legacy_project().await?;
    create!(ProjectOrigin {
        project_id: project.id,
        origin: "https://customer.example",
    })
    .await?;
    let valid = || {
        client::response().json(json!({
            "success": true, "hostname": "margindrop.example", "action": "widget_feedback",
        }))
    };
    let http = client::fake()
        .with(
            "challenges.cloudflare.com/turnstile/v0/siteverify",
            client::sequence()
                .push(client::response().json(json!({
                    "success": true, "hostname": "margindrop.example", "action": "another_flow",
                })))
                .push(client::response().json(json!({
                    "success": true, "hostname": "unrelated.example", "action": "widget_feedback",
                })))
                .push(client::response().json(json!({ "success": false })))
                .push(valid())
                .push(valid()),
        )
        .prevent_stray_requests();
    for (proof, message, status) in [
        ("wrong-action", "Wrong action", 422),
        ("wrong-host", "Wrong host", 422),
        ("invalid", "Rejected proof", 422),
        ("single-use", "Checked feedback", 201),
        ("single-use", "Replay", 422),
    ] {
        app.post(format!("/api/feedback/{}", project.id))
            .header("origin", "https://customer.example")
            .json(json!({ "message": message, "turnstile_token": proof }))
            .await
            .assert_status(status)
            .assert_header("access-control-allow-origin", "https://customer.example");
    }
    assert_eq!(laravel::db::table("feedbacks").count().await?, 1);
    http.assert_sent_count(5);
    Ok(())
}

#[laravel::test(app = with_widget_turnstile)]
async fn fails_closed_when_the_verifier_is_down(app: Application) -> laravel::Result<()> {
    let project = app::testing::legacy_project().await?;
    create!(ProjectOrigin {
        project_id: project.id,
        origin: "https://customer.example",
    })
    .await?;
    let http = laravel::http::client::fake()
        .with("challenges.cloudflare.com/turnstile/v0/siteverify", 503)
        .prevent_stray_requests();
    app.post(format!("/api/feedback/{}", project.id))
        .header("origin", "https://customer.example")
        .json(json!({ "message": "Verifier unavailable", "turnstile_token": "fixture-proof" }))
        .await
        .assert_status(503)
        .assert_header("access-control-allow-origin", "https://customer.example");
    assert_eq!(laravel::db::table("feedbacks").count().await?, 0);
    http.assert_sent_count(1);
    Ok(())
}

#[laravel::test]
async fn archived_workspace_stops_widget_embed_and_intake(app: Application) -> laravel::Result<()> {
    let project = app::testing::legacy_project().await?;
    create!(ProjectOrigin {
        project_id: project.id,
        origin: "https://customer.example",
    })
    .await?;
    app.get(format!("/embed/{}", project.id))
        .await
        .assert_ok()
        .assert_header("cache-control", "no-store")
        .assert_header_missing("etag");

    laravel::db::default_connection()?
        .query("UPDATE workspaces SET archived_at = 100 WHERE slug = 'legacy'")
        .statement()
        .await?;

    app.get(format!("/embed/{}", project.id))
        .header("if-none-match", "*")
        .await
        .assert_status(404);
    app.get(format!("/api/widget-config/{}", project.id))
        .header("if-none-match", "*")
        .await
        .assert_status(404);
    app.post(format!("/api/feedback/{}", project.id))
        .header("origin", "https://customer.example")
        .json(serde_json::json!({ "message": "Do not store this." }))
        .await
        .assert_status(403);
    app.post(format!("/api/widget-presence/{}", project.id))
        .header("origin", "https://customer.example")
        .await
        .assert_status(403);
    Ok(())
}
