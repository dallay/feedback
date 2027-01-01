use app::models::{Feedback, FeedbackNote, Project, User};
use laravel::db::{self, values};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn member(user: &User, slug: &str, role: &str) -> laravel::Result<u64> {
    let workspace_id = db::table("workspaces")
        .insert_get_id(values! { name: slug, slug: slug }, "id")
        .await?;
    db::table("workspace_memberships")
        .insert(values! { workspace_id: workspace_id, user_id: user.id, role: role })
        .await?;
    Ok(u64::try_from(workspace_id).expect("positive workspace id"))
}

#[laravel::test]
async fn unauthenticated_export_requests_redirect_to_login(app: Application) -> laravel::Result<()> {
    let project = app::testing::legacy_project().await?;

    app.get("/dashboard/export?format=csv")
        .await
        .assert_redirect_to("/login");
    app.get(format!("/projects/{}/export?format=json", project.id))
        .await
        .assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn dashboard_export_returns_filtered_csv_and_json_across_all_pages(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let second_project = create!(Project {
        name: "Docs Portal",
        workspace_id: project.workspace_id,
    })
    .await?;

    for idx in 1..=30_u32 {
        create!(Feedback {
            project_id: if idx % 2 == 0 { project.id } else { second_project.id },
            workspace_id: project.workspace_id,
            message: format!("Sprint bug #{idx:02}"),
            category: Some("bug".to_owned()),
            email: Some(format!("user{idx}@example.test")),
            status: "new",
        })
        .await?;
    }
    create!(Feedback {
        project_id: project.id,
        workspace_id: project.workspace_id,
        message: "Resolved feature request",
        category: Some("feature".to_owned()),
        email: Some("other@example.test".to_owned()),
        status: "resolved",
    })
    .await?;

    let json_response = app
        .get("/dashboard/export?format=json&status=new&category=bug&search=Sprint")
        .acting_as(&owner)
        .await;
    json_response
        .assert_ok()
        .assert_header("content-type", "application/json; charset=utf-8")
        .assert_header("cache-control", "private, no-store")
        .assert_header("x-content-type-options", "nosniff");
    let disposition = json_response
        .header("content-disposition")
        .expect("content-disposition header");
    assert!(disposition.starts_with("attachment; filename=\"margindrop-inbox-"));
    assert!(disposition.ends_with(".json\""));

    let rows: Vec<serde_json::Value> = serde_json::from_str(&json_response.text()).expect("valid json array");
    assert_eq!(rows.len(), 30);
    assert_eq!(rows[0]["message"], "Sprint bug #30");
    assert_eq!(rows[29]["message"], "Sprint bug #01");

    let csv_response = app
        .get("/dashboard/export?format=csv&status=new&category=bug&search=Sprint")
        .acting_as(&owner)
        .await;
    csv_response
        .assert_ok()
        .assert_header("content-type", "text/csv; charset=utf-8")
        .assert_header("cache-control", "private, no-store")
        .assert_header("x-content-type-options", "nosniff");
    let csv_disposition = csv_response
        .header("content-disposition")
        .expect("content-disposition header");
    assert!(csv_disposition.starts_with("attachment; filename=\"margindrop-inbox-"));
    assert!(csv_disposition.ends_with(".csv\""));

    let csv_text = csv_response.text();
    let lines: Vec<&str> = csv_text.split("\r\n").filter(|line| !line.is_empty()).collect();
    assert_eq!(lines.len(), 31); // header + 30 rows
    assert!(lines[1].contains("Sprint bug #30"));
    assert!(lines[30].contains("Sprint bug #01"));

    Ok(())
}

#[laravel::test]
async fn project_export_includes_core_fields_escapes_formulas_and_omits_internal_data(
    app: Application,
) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let other_project = create!(Project {
        name: "Other Project",
        workspace_id: project.workspace_id,
    })
    .await?;

    let canonical = create!(Feedback {
        project_id: project.id,
        workspace_id: project.workspace_id,
        message: "Canonical bug",
        category: Some("bug".to_owned()),
        status: "new",
    })
    .await?;
    let exported = create!(Feedback {
        project_id: project.id,
        workspace_id: project.workspace_id,
        canonical_feedback_id: Some(canonical.id),
        message: "=HYPERLINK(\"https://evil.example\",\"click\")",
        category: None,
        email: Some("+formula@example.test".to_owned()),
        external_issue_url: Some("https://github.com/acme/app/issues/9".to_owned()),
        reproduction_path: Some("/checkout".to_owned()),
        reproduction_app_version: Some("3.2.0".to_owned()),
        reproduction_viewport_width: Some(1200),
        reproduction_viewport_height: Some(800),
        status: "in progress",
    })
    .await?;
    create!(FeedbackNote {
        feedback_id: exported.id,
        workspace_id: project.workspace_id,
        body: "TOP_SECRET_INTERNAL_NOTE",
    })
    .await?;
    create!(Feedback {
        project_id: other_project.id,
        workspace_id: project.workspace_id,
        message: "Different project item",
        category: None,
        status: "in progress",
    })
    .await?;

    let json_response = app
        .get(format!(
            "/projects/{}/export?format=json&status=in+progress&category=uncategorized",
            project.id
        ))
        .acting_as(&owner)
        .await;
    json_response.assert_ok();
    let json_text = json_response.text();
    assert!(!json_text.contains("TOP_SECRET_INTERNAL_NOTE"));
    assert!(!json_text.contains("workspace_id"));
    assert!(!json_text.contains("Different project item"));

    let rows: Vec<serde_json::Value> = serde_json::from_str(&json_text).expect("json array");
    assert_eq!(rows.len(), 1);
    let row = &rows[0];
    assert_eq!(row["id"], exported.id);
    assert_eq!(row["project_id"], project.id);
    assert_eq!(row["project_name"], project.name);
    assert_eq!(row["status"], "in progress");
    assert!(row["category"].is_null());
    assert_eq!(row["email"], "+formula@example.test");
    assert_eq!(row["external_issue_url"], "https://github.com/acme/app/issues/9");
    assert_eq!(row["canonical_feedback_id"], canonical.id);
    assert_eq!(row["page_path"], "/checkout");
    assert_eq!(row["app_version"], "3.2.0");
    assert_eq!(row["viewport_width"], 1200);
    assert_eq!(row["viewport_height"], 800);
    assert!(row["created_at"].is_string());
    assert!(row["updated_at"].is_string());

    let csv_response = app
        .get(format!(
            "/projects/{}/export?format=csv&status=in+progress&category=uncategorized",
            project.id
        ))
        .acting_as(&owner)
        .await;
    csv_response.assert_ok();
    let csv_text = csv_response.text();
    assert!(csv_text.contains("'+formula@example.test"));
    assert!(csv_text.contains("\"'=HYPERLINK(\"\"https://evil.example\"\",\"\"click\"\")\""));
    assert!(!csv_text.contains("TOP_SECRET_INTERNAL_NOTE"));

    Ok(())
}

#[laravel::test]
async fn export_enforces_workspace_isolation_across_tenants(app: Application) -> laravel::Result<()> {
    let north = User::factory().create().await?;
    let south = User::factory().create().await?;
    let north_id = member(&north, "north", "member").await?;
    let south_id = member(&south, "south", "owner").await?;

    let north_project = create!(Project {
        name: "North App",
        workspace_id: Some(north_id),
    })
    .await?;
    let south_project = create!(Project {
        name: "South App",
        workspace_id: Some(south_id),
    })
    .await?;
    create!(Feedback {
        project_id: north_project.id,
        workspace_id: Some(north_id),
        message: "North visible report",
        status: "new",
    })
    .await?;
    create!(Feedback {
        project_id: south_project.id,
        workspace_id: Some(south_id),
        message: "South secret report",
        status: "new",
    })
    .await?;

    // North member can export their own workspace inbox via prefixed route.
    let north_export = app.get("/w/north/dashboard/export?format=json").acting_as(&north).await;
    north_export.assert_ok();
    let body = north_export.text();
    assert!(body.contains("North visible report"));
    assert!(!body.contains("South secret report"));

    // North member cannot export South's workspace or project.
    app.get("/w/south/dashboard/export?format=csv")
        .acting_as(&north)
        .await
        .assert_not_found();
    app.get(format!("/projects/{}/export?format=csv", south_project.id))
        .acting_as(&north)
        .await
        .assert_not_found();
    app.get(format!("/w/north/projects/{}/export?format=json", south_project.id))
        .acting_as(&north)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn export_rejects_invalid_or_missing_format_with_422_in_english_and_spanish(
    app: Application,
) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;

    let invalid_en = app.get("/dashboard/export?format=xml").acting_as(&owner).await;
    invalid_en
        .assert_status(422)
        .assert_header("cache-control", "private, no-store")
        .assert_header("x-content-type-options", "nosniff");
    let body_en = invalid_en.json();
    assert_eq!(body_en["code"], "invalid_format");
    assert!(body_en["message"].as_str().unwrap_or("").contains("csv or json"));

    let missing_es = app
        .get(format!("/projects/{}/export", project.id))
        .acting_as(&owner)
        .header("accept-language", "es-ES,es;q=0.9")
        .await;
    missing_es.assert_status(422);
    let body_es = missing_es.json();
    assert_eq!(body_es["code"], "invalid_format");
    assert!(body_es["message"].as_str().unwrap_or("").contains("csv o json"));

    Ok(())
}

#[laravel::test]
async fn export_routes_are_rate_limited(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let _project = app::testing::legacy_project().await?;

    for _ in 0..10 {
        app.get("/dashboard/export?format=csv")
            .acting_as(&owner)
            .await
            .assert_ok();
    }

    app.get("/dashboard/export?format=csv")
        .acting_as(&owner)
        .await
        .assert_status(429);

    Ok(())
}
