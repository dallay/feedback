use app::models::ProjectOrigin;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn owner_can_allow_an_exact_website_origin(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let project_path = format!("/projects/{}", project.id);

    app.post(format!("{project_path}/origins"))
        .acting_as(&owner)
        .from(&project_path)
        .form([("origin", "https://customer.example")])
        .await
        .assert_redirect();

    app.assert_database_has(
        "project_origins",
        json!({
            "project_id": project.id,
            "workspace_id": project.workspace_id,
            "origin": "https://customer.example",
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn allowing_an_origin_twice_is_a_noop_and_unknown_projects_stay_not_found(
    app: Application,
) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let path = format!("/projects/{}", project.id);
    let origin = "https://idempotent.example";

    for _ in 0..2 {
        app.post(format!("{path}/origins"))
            .acting_as(&owner)
            .from(&path)
            .form([("origin", origin)])
            .await
            .assert_redirect();
    }
    assert_eq!(
        ProjectOrigin::query()
            .filter(ProjectOrigin::project_id.eq(project.id) & ProjectOrigin::origin.eq(origin))
            .count()
            .await?,
        1
    );

    app.post(format!("/projects/{}/origins", i64::MAX))
        .acting_as(&owner)
        .from(&path)
        .form([("origin", "https://idempotent.example/path")])
        .await
        .assert_not_found();
    Ok(())
}

#[laravel::test]
async fn owner_cannot_allow_a_website_url_with_a_path(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let project_path = format!("/projects/{}", project.id);

    app.post(format!("{project_path}/origins"))
        .acting_as(&owner)
        .from(&project_path)
        .form([("origin", "https://customer.example/shop")])
        .await
        .assert_redirect_back_with_errors(&["origin"]);

    app.assert_database_missing(
        "project_origins",
        json!({
            "project_id": project.id,
            "origin": "https://customer.example/shop",
        }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn owner_cannot_allow_noncanonical_or_non_http_origins(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let project_path = format!("/projects/{}", project.id);

    for origin in [
        "https://customer.example/",
        "https://customer.example?campaign=summer",
        "https://user@customer.example",
        "https://customer.example:443",
        "ftp://customer.example",
        "https://*.customer.example",
    ] {
        app.post(format!("{project_path}/origins"))
            .acting_as(&owner)
            .from(&project_path)
            .form([("origin", origin)])
            .await
            .assert_redirect_back_with_errors(&["origin"]);
    }

    app.assert_database_missing("project_origins", json!({ "project_id": project.id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn owner_can_remove_an_origin_from_its_project(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let project = app::testing::legacy_project().await?;
    let origin = create!(ProjectOrigin {
        project_id: project.id,
        origin: "https://customer.example",
    })
    .await?;
    let other_project = app::testing::legacy_project().await?;
    let other_origin = create!(ProjectOrigin {
        project_id: project.id,
        origin: "https://another-customer.example",
    })
    .await?;
    let project_path = format!("/projects/{}", project.id);
    let other_project_path = format!("/projects/{}", other_project.id);

    app.delete(format!("{project_path}/origins/{}", origin.id))
        .acting_as(&owner)
        .from(&project_path)
        .await
        .assert_redirect();

    app.assert_database_missing("project_origins", json!({ "id": origin.id }))
        .await;

    app.delete(format!("/projects/{}/origins/{}", other_project.id, other_origin.id))
        .acting_as(&owner)
        .from(&other_project_path)
        .await
        .assert_not_found();

    app.assert_database_has("project_origins", json!({ "id": other_origin.id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn project_routes_bind_the_workspace_for_reads_and_writes(app: Application) -> laravel::Result<()> {
    use app::models::Project;
    use laravel::db::{self, Driver};

    let owner = app::testing::legacy_owner().await?;
    let connection = db::default_connection()?;
    let postgres = connection.driver() == Driver::Postgres;
    if postgres {
        connection
            .query(
                r"
            CREATE FUNCTION check_project_route_scope() RETURNS trigger LANGUAGE plpgsql AS $$
            DECLARE expected_workspace bigint;
            BEGIN
                IF TG_OP = 'DELETE' THEN
                    expected_workspace := OLD.workspace_id;
                ELSE
                    expected_workspace := NEW.workspace_id;
                END IF;
                IF expected_workspace IS NULL OR NULLIF(current_setting('app.workspace_id', true), '')
                    IS DISTINCT FROM expected_workspace::text THEN
                    RAISE EXCEPTION 'project route write used the wrong transaction workspace';
                END IF;
                IF TG_TABLE_NAME = 'project_origins' AND TG_OP = 'INSERT' THEN
                    IF NEW.origin = 'https://rollback.example' THEN
                        RAISE EXCEPTION 'synthetic initial-origin failure after scope verification';
                    END IF;
                END IF;
                IF TG_OP = 'DELETE' THEN RETURN OLD; END IF;
                RETURN NEW;
            END $$;
        ",
            )
            .statement()
            .await?;
        for sql in [
            "CREATE TRIGGER project_write_scope BEFORE INSERT OR UPDATE ON projects FOR EACH ROW EXECUTE FUNCTION check_project_route_scope()",
            "CREATE TRIGGER origin_write_scope BEFORE INSERT OR DELETE ON project_origins FOR EACH ROW EXECUTE FUNCTION check_project_route_scope()",
        ] {
            connection.query(sql).statement().await?;
        }
    }

    app.post("/projects")
        .acting_as(&owner)
        .form([("name", "Scoped project"), ("origin", "https://first.example")])
        .await
        .assert_redirect();
    if postgres {
        app.post("/projects")
            .acting_as(&owner)
            .form([
                ("name", "Must not leave an orphan project"),
                ("origin", "https://rollback.example"),
            ])
            .await
            .assert_status(500);
        app.assert_database_missing("projects", json!({ "name": "Must not leave an orphan project" }))
            .await;
    }
    let project = Project::first_where(Project::name.eq("Scoped project"))
        .await?
        .expect("created project");
    let path = format!("/projects/{}", project.id);
    app.patch(format!("{path}/appearance"))
        .acting_as(&owner)
        .from(&path)
        .form([
            ("button_label_en", "Share a note"),
            ("button_background_color", "#112233"),
            ("button_text_color", "#ffffff"),
            ("button_radius", "8"),
            ("button_position", "top-left"),
            ("panel_width", "420"),
        ])
        .await
        .assert_redirect();
    app.post(format!("{path}/origins"))
        .acting_as(&owner)
        .form([("origin", "https://extra.example")])
        .await
        .assert_redirect();

    let extra_origin = ProjectOrigin::first_where(
        ProjectOrigin::project_id.eq(project.id) & ProjectOrigin::origin.eq("https://extra.example"),
    )
    .await?
    .expect("added origin");
    app.delete(format!("{path}/origins/{}", extra_origin.id))
        .acting_as(&owner)
        .await
        .assert_redirect();
    app.assert_database_missing("project_origins", json!({ "id": extra_origin.id }))
        .await;

    if postgres {
        for sql in [
            "ALTER TABLE projects RENAME TO scoped_projects_fixture",
            "ALTER TABLE project_origins RENAME TO scoped_origins_fixture",
            "CREATE VIEW projects AS SELECT * FROM scoped_projects_fixture WHERE workspace_id::text = NULLIF(current_setting('app.workspace_id', true), '')",
            "CREATE VIEW project_origins AS SELECT * FROM scoped_origins_fixture WHERE workspace_id::text = NULLIF(current_setting('app.workspace_id', true), '')",
        ] {
            connection.query(sql).statement().await?;
        }
    }
    app.get("/projects")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("projects.0.id", project.id);
    app.get(&path)
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("project.button_label_en", "Share a note")
        .equals("origins.0.origin", "https://first.example")
        .missing("origins.1");
    if postgres {
        let active = connection
            .query("SELECT coalesce(current_setting('app.workspace_id', true), '')")
            .use_write_connection()
            .scalar::<String>()
            .await?;
        assert_eq!(active.as_deref(), Some(""));
    }
    Ok(())
}
