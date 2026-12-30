use app::models::{Feedback, FeedbackNote, Project, ProjectOrigin, ProjectWebhook, User};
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
async fn authenticated_users_without_a_workspace_cannot_open_private_pages(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    app.get("/dashboard").acting_as(&user).await.assert_not_found();
    app.get("/projects").acting_as(&user).await.assert_not_found();
    Ok(())
}

#[laravel::test]
async fn unqualified_urls_do_not_choose_between_multiple_memberships(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    member(&user, "north", "owner").await?;
    member(&user, "south", "member").await?;
    app.get("/projects").acting_as(&user).await.assert_not_found();
    Ok(())
}

#[laravel::test]
async fn a_workspace_member_cannot_create_projects(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    member(&user, "north", "member").await?;
    app.get("/projects")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("canCreateProject", false);
    app.post("/projects")
        .acting_as(&user)
        .from("/projects")
        .form([("name", "Not allowed"), ("origin", "https://example.test")])
        .await
        .assert_not_found();
    app.assert_database_missing("projects", json!({ "name": "Not allowed" }))
        .await;
    Ok(())
}

#[laravel::test]
async fn unassigned_projects_fail_closed_in_private_and_widget_routes(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    member(&user, "north", "owner").await?;
    let project = Project::factory().create().await?;
    create!(ProjectOrigin {
        project_id: project.id,
        origin: "https://customer.example",
    })
    .await?;
    let feedback = create!(Feedback {
        project_id: project.id,
        message: "Unassigned feedback",
        status: "new",
    })
    .await?;
    app.get(format!("/projects/{}", project.id))
        .acting_as(&user)
        .await
        .assert_not_found();
    app.patch(format!("/projects/{}/feedback/{}/status", project.id, feedback.id))
        .acting_as(&user)
        .form([("status", "resolved")])
        .await
        .assert_not_found();
    app.get(format!("/embed/{}", project.id)).await.assert_not_found();
    app.post(format!("/api/feedback/{}", project.id))
        .header("origin", "https://customer.example")
        .json(json!({ "message": "Must not enter an unassigned project" }))
        .await
        .assert_status(403)
        .assert_header_missing("access-control-allow-origin");
    app.post(format!("/api/widget-presence/{}", project.id))
        .header("origin", "https://customer.example")
        .await
        .assert_status(403);
    app.assert_database_missing(
        "feedbacks",
        json!({ "message": "Must not enter an unassigned project" }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn projects_and_paginated_inbox_only_show_the_members_workspace(app: Application) -> laravel::Result<()> {
    let north = User::factory().create().await?;
    let south = User::factory().create().await?;
    let north_id = member(&north, "north", "owner").await?;
    let south_id = member(&south, "south", "owner").await?;
    let north_project = create!(Project {
        name: "North site",
        workspace_id: Some(north_id)
    })
    .await?;
    let south_project = create!(Project {
        name: "South site",
        workspace_id: Some(south_id)
    })
    .await?;
    let north_note = create!(Feedback {
        project_id: north_project.id,
        workspace_id: Some(north_id),
        message: "Same search term, north",
        reproduction_path: Some("/north/support".to_owned()),
        reproduction_app_version: Some("north-2.1".to_owned()),
        reproduction_viewport_width: Some(1200),
        reproduction_viewport_height: Some(800),
        status: "new",
    })
    .await?;
    let south_note = create!(Feedback {
        project_id: south_project.id,
        workspace_id: Some(south_id),
        message: "Same search term, south",
        reproduction_path: Some("/south/support".to_owned()),
        reproduction_app_version: Some("south-5.3".to_owned()),
        reproduction_viewport_width: Some(1400),
        reproduction_viewport_height: Some(900),
        status: "new",
    })
    .await?;
    let north_related = create!(Feedback {
        project_id: north_project.id,
        workspace_id: Some(north_id),
        canonical_feedback_id: Some(north_note.id),
        message: "Related north report",
        status: "new",
    })
    .await?;
    let south_related = create!(Feedback {
        project_id: south_project.id,
        workspace_id: Some(south_id),
        canonical_feedback_id: Some(south_note.id),
        message: "Related south report",
        status: "new",
    })
    .await?;

    for (feedback_id, workspace_id) in [(north_note.id, north_id), (south_note.id, south_id)] {
        create!(FeedbackNote {
            feedback_id,
            workspace_id: Some(workspace_id),
            body: "Existing workspace note",
        })
        .await?;
    }

    let connection = db::default_connection()?;
    let postgres = connection.driver() == db::Driver::Postgres;
    if postgres {
        assert_eq!(Feedback::query().count().await?, 4);
        connection
            .query(include_str!("fixtures/private_http_role.sql"))
            .unprepared()
            .await?;
        assert_private_http_is_unscoped().await?;
    }

    for (
        user,
        project_id,
        feedback_id,
        related_feedback_id,
        expected_path,
        expected_version,
        other_project,
        other_feedback,
    ) in [
        (
            &north,
            north_project.id,
            north_note.id,
            north_related.id,
            "/north/support",
            "north-2.1",
            south_project.id,
            south_note.id,
        ),
        (
            &south,
            south_project.id,
            south_note.id,
            south_related.id,
            "/south/support",
            "south-5.3",
            north_project.id,
            north_note.id,
        ),
    ] {
        app.get("/projects")
            .acting_as(user)
            .await
            .assert_inertia()
            .equals("projects.0.id", project_id)
            .missing("projects.1");
        app.get("/dashboard?search=Same&status=new")
            .acting_as(user)
            .await
            .assert_inertia()
            .equals("messages.0.id", feedback_id)
            .equals("pagination.total", 1)
            .missing("messages.1");
        app.get(format!("/projects/{project_id}/feedback/{feedback_id}"))
            .acting_as(user)
            .await
            .assert_inertia()
            .equals("feedback.id", feedback_id)
            .equals("reproductionContext.page_path", expected_path)
            .equals("reproductionContext.app_version", expected_version)
            .missing("feedback.reproduction_path")
            .missing("feedback.workspace_id")
            .missing("relatedFeedback.0.workspace_id")
            .missing("notes.0.workspace_id")
            .equals("duplicateCount", 2)
            .equals("relatedFeedback.0.id", related_feedback_id)
            .equals("notes.0.body", "Existing workspace note")
            .missing("notes.1");
        app.post(format!("/projects/{project_id}/feedback/{feedback_id}/notes"))
            .acting_as(user)
            .form([("body", "Authorized workspace note")])
            .await
            .assert_redirect();
        if postgres {
            assert_private_http_is_unscoped().await?;
        }
        app.get(format!("/projects/{other_project}"))
            .acting_as(user)
            .await
            .assert_not_found();
        app.get(format!("/projects/{other_project}/feedback/{other_feedback}"))
            .acting_as(user)
            .await
            .assert_not_found();
        app.post(format!("/projects/{other_project}/origins"))
            .acting_as(user)
            .form([("origin", "https://not-added.example")])
            .await
            .assert_not_found();
        app.post(format!("/projects/{other_project}/feedback/{other_feedback}/notes"))
            .acting_as(user)
            .form([("body", "not added")])
            .await
            .assert_not_found();
    }

    if postgres {
        assert_private_http_is_unscoped().await?;
        connection.query("RESET ROLE").statement().await?;
    }
    app.assert_database_missing("project_origins", json!({ "origin": "https://not-added.example" }))
        .await;
    app.assert_database_missing("feedback_notes", json!({ "body": "not added" }))
        .await;
    for (feedback_id, workspace_id) in [(north_note.id, north_id), (south_note.id, south_id)] {
        app.assert_database_has(
            "feedback_notes",
            json!({ "feedback_id": feedback_id, "workspace_id": workspace_id, "body": "Authorized workspace note" }),
        )
        .await;
    }
    Ok(())
}

async fn assert_private_http_is_unscoped() -> laravel::Result<()> {
    let identity = db::default_connection()?
        .query("SELECT current_user::text")
        .use_write_connection()
        .scalar::<String>()
        .await?;
    assert_eq!(identity.as_deref(), Some("feedback_private_http_test"));
    assert_no_postgres_workspace().await?;
    assert_eq!(Project::query().count().await?, 0);
    assert_eq!(Feedback::query().count().await?, 0);
    assert_eq!(FeedbackNote::query().count().await?, 0);
    Ok(())
}

#[laravel::test]
async fn new_projects_take_the_owners_workspace_from_the_server(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let other = User::factory().create().await?;
    let own_workspace = member(&user, "north", "owner").await?;
    let other_workspace = member(&other, "south", "owner").await?.to_string();

    app.post("/projects")
        .acting_as(&user)
        .from("/projects")
        .form([
            ("name", "North project"),
            ("origin", "https://north.example"),
            ("workspace_id", &other_workspace),
        ])
        .await
        .assert_redirect();
    app.assert_database_has(
        "projects",
        json!({ "name": "North project", "workspace_id": own_workspace }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn members_can_triage_but_cannot_manage_project_origins(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let workspace_id = member(&user, "north", "member").await?;
    let project = create!(Project {
        name: "North site",
        workspace_id: Some(workspace_id)
    })
    .await?;
    let item = create!(Feedback {
        project_id: project.id,
        message: "Please look at this",
        status: "new"
    })
    .await?;
    let url = format!("/projects/{}/feedback/{}", project.id, item.id);

    app.get(&url).acting_as(&user).await.assert_ok();
    app.patch(format!("{url}/status"))
        .acting_as(&user)
        .from(&url)
        .form([("status", "resolved")])
        .await
        .assert_redirect();
    app.post(format!("/projects/{}/origins", project.id))
        .acting_as(&user)
        .form([("origin", "https://not-added.example")])
        .await
        .assert_not_found();
    app.assert_database_has("feedbacks", json!({ "id": item.id, "status": "resolved" }))
        .await;
    Ok(())
}

#[laravel::test]
async fn explicit_workspace_selection_keeps_each_tab_scoped_and_hides_nonmemberships(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let outsider = User::factory().create().await?;
    let north = member(&user, "north", "owner").await?;
    let south = member(&user, "south", "member").await?;
    let hidden = member(&outsider, "other", "owner").await?;
    for (name, workspace_id) in [("North site", north), ("South site", south), ("Other site", hidden)] {
        create!(Project {
            name: name,
            workspace_id: Some(workspace_id)
        })
        .await?;
    }

    app.get("/dashboard")
        .acting_as(&user)
        .await
        .assert_redirect_to("/workspaces");
    app.get("/workspaces")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Workspaces/Index")
        .equals("workspaces.0.slug", "north")
        .equals("workspaces.1.slug", "south")
        .missing("workspaces.2");
    for (slug, name) in [
        ("north", "North site"),
        ("south", "South site"),
        ("north", "North site"),
    ] {
        app.get(format!("/w/{slug}/projects"))
            .acting_as(&user)
            .await
            .assert_inertia()
            .equals("workspaceBase", format!("/w/{slug}"))
            .equals("projects.0.name", name)
            .missing("projects.1");
    }
    app.get("/w/other/projects").acting_as(&user).await.assert_not_found();
    app.get("/w/none/projects").acting_as(&user).await.assert_not_found();

    let south_project = Project::first_where(Project::name.eq("South site"))
        .await?
        .expect("south project exists");
    let feedback = create!(Feedback {
        project_id: south_project.id,
        message: "Only visible in the selected workspace",
        status: "new",
    })
    .await?;
    app.get(format!("/w/north/projects/{}", south_project.id))
        .acting_as(&user)
        .await
        .assert_not_found();
    app.patch(format!(
        "/w/north/projects/{}/feedback/{}/status",
        south_project.id, feedback.id
    ))
    .acting_as(&user)
    .form([("status", "resolved")])
    .await
    .assert_not_found();
    app.patch(format!(
        "/w/south/projects/{}/feedback/{}/status",
        south_project.id, feedback.id
    ))
    .acting_as(&user)
    .form([("status", "resolved")])
    .await
    .assert_redirect();
    app.assert_database_has("feedbacks", json!({ "id": feedback.id, "status": "resolved" }))
        .await;

    app.post("/w/north/projects")
        .acting_as(&user)
        .from("/w/north/projects")
        .form([("name", "Scoped create"), ("origin", "https://north.example")])
        .await
        .assert_redirect();
    app.assert_database_has("projects", json!({ "name": "Scoped create", "workspace_id": north }))
        .await;
    app.post("/w/south/projects")
        .acting_as(&user)
        .form([("name", "Not allowed"), ("origin", "https://south.example")])
        .await
        .assert_not_found();
    Ok(())
}

#[laravel::test]
async fn public_widget_writes_follow_the_saved_project_and_origin(app: Application) -> laravel::Result<()> {
    let north = app::testing::legacy_project().await?;
    let user = User::factory().create().await?;
    let south_id = member(&user, "south", "owner").await?;
    let south = create!(Project {
        name: "South website",
        workspace_id: Some(south_id)
    })
    .await?;
    let north_origin = create!(ProjectOrigin {
        project_id: north.id,
        origin: "https://north.example"
    })
    .await?;
    let south_origin = create!(ProjectOrigin {
        project_id: south.id,
        origin: "https://south.example"
    })
    .await?;

    if db::default_connection()?.driver() == db::Driver::Postgres {
        let connection = db::default_connection()?;
        connection
            .query(
                r"
            CREATE FUNCTION check_widget_workspace_context() RETURNS trigger LANGUAGE plpgsql AS $$
            BEGIN
                IF NULLIF(current_setting('app.workspace_id', true), '')
                    IS DISTINCT FROM (SELECT workspace_id::text FROM projects WHERE id = NEW.project_id)
                THEN
                    RAISE EXCEPTION 'widget write used the wrong transaction workspace';
                END IF;
                IF TG_TABLE_NAME = 'feedbacks' THEN
                    IF NEW.message = 'Synthetic rollback' THEN
                        RAISE EXCEPTION 'synthetic rollback after checking the workspace';
                    END IF;
                END IF;
                RETURN NEW;
            END $$;
        ",
            )
            .statement()
            .await?;
        connection
            .query(
                "
            CREATE TRIGGER check_widget_feedback_context BEFORE INSERT ON feedbacks
            FOR EACH ROW EXECUTE FUNCTION check_widget_workspace_context();
        ",
            )
            .statement()
            .await?;
        connection
            .query(
                "
            CREATE TRIGGER check_widget_presence_context BEFORE UPDATE ON project_origins
            FOR EACH ROW EXECUTE FUNCTION check_widget_workspace_context();
        ",
            )
            .statement()
            .await?;
    }

    app.post(format!("/api/feedback/{}", south.id))
        .header("origin", "https://north.example")
        .json(json!({
            "message": "Wrong origin",
            "workspace_id": south_id,
            "category": "bug",
            "reproduction_context": {
                "page_path": "/north/private",
                "viewport": { "width": 1200, "height": 800 },
            },
        }))
        .await
        .assert_status(403)
        .assert_header_missing("access-control-allow-origin");
    app.post(format!("/api/feedback/{}", north.id))
        .header("origin", "https://north.example")
        .json(json!({
            "message": "Saved to the authorized project",
            "workspace_id": south_id,
            "category": "bug",
            "reproduction_context": {
                "page_path": "/north/support",
                "app_version": "north-2.1",
                "viewport": { "width": 1200, "height": 800 },
            },
        }))
        .await
        .assert_created();
    app.post(format!("/api/widget-presence/{}", north.id))
        .header("origin", "https://north.example")
        .await
        .assert_no_content();
    app.assert_database_has(
        "feedbacks",
        json!({
            "project_id": north.id,
            "workspace_id": north.workspace_id,
            "message": "Saved to the authorized project",
            "reproduction_path": "/north/support",
            "reproduction_app_version": "north-2.1",
            "reproduction_viewport_width": 1200,
            "reproduction_viewport_height": 800,
        }),
    )
    .await;
    app.assert_database_missing("feedbacks", json!({ "project_id": south.id }))
        .await;
    app.assert_database_missing(
        "project_origins",
        json!({ "id": north_origin.id, "last_seen_at": null }),
    )
    .await;
    app.assert_database_has(
        "project_origins",
        json!({ "id": south_origin.id, "last_seen_at": null }),
    )
    .await;
    if db::default_connection()?.driver() == db::Driver::Postgres {
        assert_no_postgres_workspace().await?;
        app.post(format!("/api/feedback/{}", north.id))
            .header("origin", "https://north.example")
            .json(json!({
                "message": "Synthetic rollback",
                "category": "bug",
                "reproduction_context": {
                    "page_path": "/north/rollback",
                    "viewport": { "width": 1200, "height": 800 },
                },
            }))
            .await
            .assert_status(500);
        app.assert_database_missing(
            "feedbacks",
            json!({ "message": "Synthetic rollback", "reproduction_path": "/north/rollback" }),
        )
        .await;
        assert_no_postgres_workspace().await?;
    }
    app.post(format!("/api/feedback/{}", south.id))
        .header("origin", "https://south.example")
        .json(json!({ "message": "South report", "workspace_id": north.workspace_id }))
        .await
        .assert_created();
    app.post(format!("/api/widget-presence/{}", south.id))
        .header("origin", "https://south.example")
        .await
        .assert_no_content();
    if db::default_connection()?.driver() == db::Driver::Postgres {
        assert_no_postgres_workspace().await?;
    }
    Ok(())
}

async fn assert_no_postgres_workspace() -> laravel::Result<()> {
    let workspace = db::default_connection()?
        .query("SELECT coalesce(current_setting('app.workspace_id', true), '')")
        .use_write_connection()
        .scalar::<String>()
        .await?;
    assert_eq!(workspace.as_deref(), Some(""));
    Ok(())
}

#[laravel::test]
async fn public_widget_routes_work_under_restricted_postgres_role(app: Application) -> laravel::Result<()> {
    let connection = db::default_connection()?;
    if connection.driver() != db::Driver::Postgres {
        return Ok(());
    }

    let north = app::testing::legacy_project().await?;
    let user = User::factory().create().await?;
    let south_id = member(&user, "widget-south", "owner").await?;
    let south = create!(Project {
        name: "South private project name",
        workspace_id: Some(south_id)
    })
    .await?;
    let north_origin = create!(ProjectOrigin {
        project_id: north.id,
        workspace_id: north.workspace_id,
        origin: "https://north.example"
    })
    .await?;
    let south_origin = create!(ProjectOrigin {
        project_id: south.id,
        workspace_id: south.workspace_id,
        origin: "https://south.example"
    })
    .await?;
    let secret_ciphertext = laravel::crypt::encrypt_string("whsec_test")?;
    create!(ProjectWebhook {
        workspace_id: north.workspace_id,
        project_id: north.id,
        endpoint_url: "https://hooks.north.example/events",
        secret_ciphertext: &secret_ciphertext,
        active: true,
    })
    .await?;
    create!(ProjectWebhook {
        workspace_id: south.workspace_id,
        project_id: south.id,
        endpoint_url: "https://hooks.south.example/events",
        secret_ciphertext: &secret_ciphertext,
        active: true,
    })
    .await?;
    let _queue = laravel::queue::fake();

    connection
        .query(include_str!("fixtures/public_widget_role.sql"))
        .unprepared()
        .await?;
    let active_role = connection.query("SELECT current_user::text").scalar::<String>().await?;
    assert_eq!(active_role.as_deref(), Some("feedback_public_widget_test"));

    app.get("/embed/0").await.assert_not_found();
    for (project, allowed_origin, other_origin) in [
        (&north, "https://north.example", "https://south.example"),
        (&south, "https://south.example", "https://north.example"),
    ] {
        app.get(format!("/embed/{}", project.id))
            .await
            .assert_ok()
            .assert_header("content-security-policy", &format!("frame-ancestors {allowed_origin}"))
            .assert_dont_see("South private project name");
        app.request(laravel::http::Method::OPTIONS, format!("/api/feedback/{}", project.id))
            .header("origin", allowed_origin)
            .header("access-control-request-method", "POST")
            .await
            .assert_no_content()
            .assert_header("access-control-allow-origin", allowed_origin);
        app.post(format!("/api/feedback/{}", project.id))
            .header("origin", other_origin)
            .json(json!({ "message": "Unauthorized" }))
            .await
            .assert_status(403)
            .assert_header_missing("access-control-allow-origin");
        app.post(format!("/api/feedback/{}", project.id))
            .header("origin", allowed_origin)
            .json(json!({ "message": "Authorized" }))
            .await
            .assert_created()
            .assert_header("access-control-allow-origin", allowed_origin);
        app.post(format!("/api/widget-presence/{}", project.id))
            .header("origin", allowed_origin)
            .await
            .assert_no_content();
        assert_no_postgres_workspace().await?;
        let bootstrap = connection
            .query("SELECT coalesce(current_setting('app.widget_project_id', true), '')")
            .scalar::<String>()
            .await?;
        assert_eq!(bootstrap.as_deref(), Some(""));
        for table in ["projects", "project_origins", "feedbacks"] {
            assert_eq!(db::table(table).count().await?, 0, "unscoped read from {table}");
        }
    }

    connection.query("RESET ROLE").unprepared().await?;
    for (project, origin) in [(&north, &north_origin), (&south, &south_origin)] {
        app.assert_database_has(
            "feedbacks",
            json!({ "project_id": project.id, "workspace_id": project.workspace_id, "message": "Authorized" }),
        )
        .await;
        app.assert_database_missing("project_origins", json!({ "id": origin.id, "last_seen_at": null }))
            .await;
    }
    app.assert_database_missing("feedbacks", json!({ "message": "Unauthorized" }))
        .await;
    for (project, workspace_id) in [(&north, north.workspace_id), (&south, south.workspace_id)] {
        app.assert_database_has(
            "webhook_deliveries",
            json!({
                "project_id": project.id,
                "workspace_id": workspace_id,
                "event_type": "feedback.submitted",
            }),
        )
        .await;
    }
    Ok(())
}

#[laravel::test]
async fn dashboard_metrics_follow_the_authorized_workspace_and_ignore_inbox_search(
    app: Application,
) -> laravel::Result<()> {
    app.travel_to("2026-12-14T12:00:00Z".parse::<laravel::time::Timestamp>().unwrap());
    let north = User::factory().create().await?;
    let south = User::factory().create().await?;
    let north_id = member(&north, "metrics-north", "owner").await?;
    let south_id = member(&south, "metrics-south", "owner").await?;
    let north_site = create!(Project {
        name: "North",
        workspace_id: Some(north_id)
    })
    .await?;
    let south_site = create!(Project {
        name: "South",
        workspace_id: Some(south_id)
    })
    .await?;
    for (project_id, workspace_id, status) in [
        (north_site.id, north_id, "new"),
        (north_site.id, north_id, "in progress"),
        (north_site.id, north_id, "resolved"),
        (south_site.id, south_id, "resolved"),
    ] {
        create!(Feedback {
            project_id: project_id,
            workspace_id: Some(workspace_id),
            message: "Synthetic report",
            status: status
        })
        .await?;
    }
    let old_report = create!(Feedback {
        project_id: north_site.id,
        workspace_id: Some(north_id),
        message: "Earlier report",
        status: "resolved",
    })
    .await?;
    db::table("feedbacks")
        .filter(db::col("id").eq(old_report.id))
        .update(values! { created_at: "2026-12-01T10:00:00Z".parse::<laravel::time::Timestamp>().unwrap() })
        .await?;
    app.get("/w/metrics-north/dashboard?days=30")
        .acting_as(&north)
        .await
        .assert_inertia()
        .equals("metrics.received", 4)
        .equals("metrics.resolved", 2)
        .equals("metrics.activity.16.count", 1)
        .equals("metrics.activity.29.count", 3);
    app.get("/w/metrics-north/dashboard?search=not-found&days=7")
        .acting_as(&north)
        .await
        .assert_inertia()
        .equals("pagination.total", 0)
        .equals("metrics.days", 7)
        .equals("metrics.received", 3)
        .equals("metrics.new", 1)
        .equals("metrics.inProgress", 1)
        .equals("metrics.resolved", 1)
        .equals("metrics.activity.0.count", 0)
        .equals("metrics.activity.6.count", 3);
    app.get("/w/metrics-south/dashboard")
        .acting_as(&north)
        .await
        .assert_not_found();
    app.get("/w/metrics-south/dashboard?days=999")
        .acting_as(&south)
        .await
        .assert_inertia()
        .equals("metrics.days", 30)
        .equals("metrics.received", 1)
        .equals("metrics.resolved", 1);
    Ok(())
}

#[laravel::test]
async fn sidebar_lists_only_the_current_accounts_workspaces(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let other = User::factory().create().await?;
    member(&user, "sidebar-north", "owner").await?;
    member(&user, "sidebar-south", "member").await?;
    member(&other, "sidebar-hidden", "owner").await?;
    app.get("/w/sidebar-south/dashboard")
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("workspaceNavigation.active.slug", "sidebar-south")
        .equals("workspaceNavigation.items.0.slug", "sidebar-north")
        .equals("workspaceNavigation.items.1.slug", "sidebar-south")
        .equals("workspaceNavigation.account.email", user.email)
        .equals("workspaceNavigation.appVersion", env!("CARGO_PKG_VERSION"));
    Ok(())
}

#[laravel::test]
async fn dashboard_remembers_only_an_authorized_workspace_and_preserves_explicit_urls(
    app: Application,
) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let other = User::factory().create().await?;
    member(&user, "remember-north", "owner").await?;
    member(&user, "remember-south", "member").await?;
    member(&other, "remember-hidden", "owner").await?;
    let recent = json!({ "last_workspace": "remember-south" });
    app.get("/dashboard")
        .acting_as(&user)
        .with_session(&recent)
        .await
        .assert_redirect_to("/w/remember-south/dashboard");
    app.get("/w/remember-north/dashboard")
        .acting_as(&user)
        .with_session(&recent)
        .await
        .assert_inertia()
        .equals("workspaceNavigation.active.slug", "remember-north");
    app.get("/dashboard")
        .acting_as(&user)
        .with_session(json!({ "last_workspace": "remember-hidden" }))
        .await
        .assert_redirect_to("/workspaces");
    Ok(())
}

#[laravel::test]
async fn dashboard_and_project_reads_include_authorized_legacy_feedback_without_workspace_label(
    app: Application,
) -> laravel::Result<()> {
    app.travel_to("2026-12-14T12:00:00Z".parse::<laravel::time::Timestamp>().unwrap());
    let north = User::factory().create().await?;
    let south = User::factory().create().await?;
    let north_id = member(&north, "legacy-north", "owner").await?;
    let south_id = member(&south, "legacy-south", "owner").await?;
    let north_project = create!(Project {
        name: "Legacy North Project",
        workspace_id: Some(north_id),
    })
    .await?;
    let north_unlabeled_only_project = create!(Project {
        name: "Legacy North Unlabeled Only",
        workspace_id: Some(north_id),
    })
    .await?;
    let south_project = create!(Project {
        name: "Legacy South Project",
        workspace_id: Some(south_id),
    })
    .await?;
    let unassigned_project = Project::factory().create().await?;

    // Authorized legacy record in north workspace with absent (NULL) workspace_id label.
    let north_legacy = create!(Feedback {
        project_id: north_unlabeled_only_project.id,
        workspace_id: None,
        message: "Authorized legacy report without label",
        category: Some("bug".to_owned()),
        status: "resolved",
    })
    .await?;
    // Labeled record in north workspace.
    let north_labeled = create!(Feedback {
        project_id: north_project.id,
        workspace_id: Some(north_id),
        message: "Labeled north report",
        category: Some("feature".to_owned()),
        status: "new",
    })
    .await?;
    // Unlabeled legacy record in south workspace (must never leak into north).
    let south_legacy = create!(Feedback {
        project_id: south_project.id,
        workspace_id: None,
        message: "Authorized legacy report without label",
        category: Some("bug".to_owned()),
        status: "resolved",
    })
    .await?;
    // Unlabeled record on an unassigned project (must never leak into either workspace).
    create!(Feedback {
        project_id: unassigned_project.id,
        workspace_id: None,
        message: "Authorized legacy report without label",
        category: Some("bug".to_owned()),
        status: "resolved",
    })
    .await?;

    // North dashboard full load includes both unlabeled legacy and labeled north records in inbox and metrics.
    let north_initial = app
        .get("/w/legacy-north/dashboard?days=30")
        .acting_as(&north)
        .await
        .assert_inertia();
    north_initial
        .component("Dashboard")
        .equals("pagination.total", 2)
        .equals("messages.0.id", north_labeled.id)
        .equals("messages.1.id", north_legacy.id)
        .missing("messages.2")
        .equals("metrics.days", 30)
        .equals("metrics.received", 2)
        .equals("metrics.new", 1)
        .equals("metrics.resolved", 1);

    // Partial reload filtering to the unlabeled legacy record returns it and omits metrics.
    let version = north_initial.page().version.as_str();
    app.get("/w/legacy-north/dashboard?days=30&status=resolved&category=bug&search=without%20label")
        .acting_as(&north)
        .header("x-inertia", "true")
        .header("x-inertia-version", version)
        .header("x-inertia-partial-component", "Dashboard")
        .header(
            "x-inertia-partial-data",
            "messages,pagination,selectedStatus,selectedCategory,selectedSearch",
        )
        .await
        .assert_inertia()
        .component("Dashboard")
        .equals("pagination.total", 1)
        .equals("messages.0.id", north_legacy.id)
        .missing("messages.1")
        .missing("metrics");

    // Project detail `hasFeedback` (EXISTS) and project inbox include unlabeled legacy records.
    app.get(format!("/w/legacy-north/projects/{}", north_unlabeled_only_project.id))
        .acting_as(&north)
        .await
        .assert_inertia()
        .component("Projects/Show")
        .equals("hasFeedback", true)
        .equals("pagination.total", 1)
        .equals("messages.0.id", north_legacy.id)
        .missing("messages.1");

    // South sees only its own unlabeled legacy record, never north's or unassigned projects' records.
    app.get("/w/legacy-south/dashboard?days=30")
        .acting_as(&south)
        .await
        .assert_inertia()
        .component("Dashboard")
        .equals("pagination.total", 1)
        .equals("messages.0.id", south_legacy.id)
        .missing("messages.1")
        .equals("metrics.received", 1)
        .equals("metrics.resolved", 1);

    Ok(())
}
