use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use app::models::{Project, ProjectOrigin, User};
use laravel::db::{self, Driver, col, values};
use laravel::model::create;
use laravel::testing::prelude::*;
use tokio::sync::{OnceCell, oneshot};

const TEST_ORIGIN: &str = "https://customer.example";

static MIGRATED: OnceCell<()> = OnceCell::const_new();
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn unique_slug(prefix: &str) -> String {
    let seq = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}-{}-{seq}", std::process::id())
}

fn concurrent_postgres_app() -> Application {
    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "true"),
            ("BCRYPT_ROUNDS", "4"),
            ("BROADCAST_CONNECTION", "discard"),
            ("CACHE_STORE", "memory"),
            ("FEATURE_STORE", "memory"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("MAIL_FROM_ADDRESS", "feedback@example.test"),
            ("MAIL_FROM_NAME", "Feedback Test"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("SEARCH_ENGINE", "database"),
            ("SESSION_DRIVER", "memory"),
            ("SMS_SENDER", "log"),
            ("WORKFLOW_STORE", "memory"),
        ])
        .create()
}

async fn ensure_postgres_migrated(app: &Application) -> laravel::Result<bool> {
    let is_postgres = app
        .scope(async || Ok::<_, laravel::Error>(db::default_connection()?.driver() == Driver::Postgres))
        .await?;
    if !is_postgres {
        return Ok(false);
    }
    MIGRATED
        .get_or_init(|| async {
            app.command("migrate").await.assert_successful();
        })
        .await;
    Ok(true)
}

async fn create_workspace(slug: &str, owner: &User) -> laravel::Result<u64> {
    let id = db::table("workspaces")
        .insert_get_id(values! { name: slug, slug: slug }, "id")
        .await?;
    db::table("workspace_memberships")
        .insert(values! { workspace_id: id, user_id: owner.id, role: "owner" })
        .await?;
    u64::try_from(id).map_err(|_| laravel::abort(500))
}

async fn create_project_with_origin(workspace_id: u64, name: &str) -> laravel::Result<Project> {
    let project = create!(Project {
        name: name,
        workspace_id: Some(workspace_id),
    })
    .await?;
    create!(ProjectOrigin {
        project_id: project.id,
        origin: TEST_ORIGIN,
    })
    .await?;
    Ok(project)
}

async fn cleanup_workspace_and_users(workspace_id: u64, user_ids: &[u64]) -> laravel::Result<()> {
    db::table("projects")
        .filter(col("workspace_id").eq(workspace_id))
        .delete()
        .await?;
    db::table("workspace_memberships")
        .filter(col("workspace_id").eq(workspace_id))
        .delete()
        .await?;
    db::table("workspaces")
        .filter(col("id").eq(workspace_id))
        .delete()
        .await?;
    for &user_id in user_ids {
        db::table("users").filter(col("id").eq(user_id)).delete().await?;
    }
    Ok(())
}

#[tokio::test]
async fn concurrent_feedback_submissions_and_presence_share_workspace_row_locks_on_postgres() -> laravel::Result<()> {
    let app = concurrent_postgres_app();
    if !ensure_postgres_migrated(&app).await? {
        return Ok(());
    }

    let slug = unique_slug("pg-shared-feedback");
    let (owner, workspace_id, project) = app
        .scope(async || {
            let owner = User::factory().create().await?;
            let workspace_id = create_workspace(&slug, &owner).await?;
            let project = create_project_with_origin(workspace_id, "Shared lock project").await?;
            Ok::<_, laravel::Error>((owner, workspace_id, project))
        })
        .await?;

    let (locked_tx, locked_rx) = oneshot::channel::<()>();
    let (release_tx, release_rx) = oneshot::channel::<()>();
    let holder_app = app.clone();
    let holder = tokio::spawn(async move {
        holder_app
            .scope(async || {
                db::transaction(async move |tx| {
                    let row = tx
                        .query("SELECT id FROM workspaces WHERE id = $1 AND archived_at IS NULL FOR KEY SHARE")
                        .bind(workspace_id)
                        .scalar::<u64>()
                        .await?;
                    assert_eq!(row, Some(workspace_id));
                    let _ = locked_tx.send(());
                    let _ = release_rx.await;
                    Ok(())
                })
                .await
            })
            .await
    });

    locked_rx.await.map_err(|_| laravel::abort(500))?;

    // While another transaction holds a shared lock on the workspace row, two simultaneous
    // feedback submissions and two simultaneous presence pings must complete without blocking
    // or deadlocking on `workspaces` or `project_origins`.
    let feedback_path = format!("/api/feedback/{}", project.id);
    let presence_path = format!("/api/widget-presence/{}", project.id);

    let (first_feedback, second_feedback, first_presence, second_presence) =
        tokio::time::timeout(Duration::from_secs(5), async {
            tokio::join!(
                app.post(&feedback_path)
                    .header("origin", TEST_ORIGIN)
                    .json(json!({ "message": "Concurrent feedback 1", "category": "feature" })),
                app.post(&feedback_path)
                    .header("origin", TEST_ORIGIN)
                    .json(json!({ "message": "Concurrent feedback 2", "category": "bug" })),
                app.post(&presence_path).header("origin", TEST_ORIGIN),
                app.post(&presence_path).header("origin", TEST_ORIGIN),
            )
        })
        .await
        .map_err(|_| laravel::abort(500))?;

    first_feedback.assert_status(201);
    second_feedback.assert_status(201);
    first_presence.assert_no_content();
    second_presence.assert_no_content();

    let _ = release_tx.send(());
    holder.await.map_err(|_| laravel::abort(500))??;

    app.scope(async || {
        let persisted = db::table("feedbacks")
            .filter(col("project_id").eq(project.id))
            .count()
            .await?;
        assert_eq!(persisted, 2);
        cleanup_workspace_and_users(workspace_id, &[owner.id]).await
    })
    .await
}

#[tokio::test]
async fn workspace_archival_waits_for_in_flight_shared_lock_and_rejects_subsequent_writes() -> laravel::Result<()> {
    let app = concurrent_postgres_app();
    if !ensure_postgres_migrated(&app).await? {
        return Ok(());
    }

    let slug = unique_slug("pg-archive-wait");
    let (owner, workspace_id, project) = app
        .scope(async || {
            let owner = User::factory().create().await?;
            let workspace_id = create_workspace(&slug, &owner).await?;
            let project = create_project_with_origin(workspace_id, "Archive wait project").await?;
            Ok::<_, laravel::Error>((owner, workspace_id, project))
        })
        .await?;

    let (locked_tx, locked_rx) = oneshot::channel::<()>();
    let (release_tx, release_rx) = oneshot::channel::<()>();
    let writer_app = app.clone();
    let project_id = project.id;
    let in_flight_writer = tokio::spawn(async move {
        writer_app
            .scope(async || {
                db::transaction(async move |tx| {
                    let row = tx
                        .query(
                            "SELECT projects.id \
                             FROM project_origins \
                             INNER JOIN projects ON project_origins.project_id = projects.id \
                             INNER JOIN workspaces ON projects.workspace_id = workspaces.id \
                             WHERE workspaces.archived_at IS NULL \
                               AND projects.id = $1 \
                               AND projects.workspace_id = $2 \
                               AND project_origins.origin = $3 \
                             LIMIT 1 \
                             FOR KEY SHARE",
                        )
                        .bind(project_id)
                        .bind(workspace_id)
                        .bind(TEST_ORIGIN)
                        .scalar::<u64>()
                        .await?;
                    assert_eq!(row, Some(project_id));
                    let _ = locked_tx.send(());
                    let _ = release_rx.await;
                    Ok(())
                })
                .await
            })
            .await
    });

    locked_rx.await.map_err(|_| laravel::abort(500))?;

    // Start sole-owner workspace archival (`FOR UPDATE`) while the shared lock is held.
    let archive_app = app.clone();
    let archive_owner = owner.clone();
    let archive_slug = slug.clone();
    let archive_task = tokio::spawn(async move {
        archive_app
            .post(format!("/w/{archive_slug}/settings/leave"))
            .acting_as(&archive_owner)
            .json(json!({}))
            .await
    });

    // Archival must wait until the in-flight shared lock transaction commits.
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert!(!archive_task.is_finished());

    let _ = release_tx.send(());
    in_flight_writer.await.map_err(|_| laravel::abort(500))??;

    let archive_response = tokio::time::timeout(Duration::from_secs(5), archive_task)
        .await
        .map_err(|_| laravel::abort(500))?
        .map_err(|_| laravel::abort(500))?;
    archive_response.assert_ok();

    app.scope(async || {
        assert!(
            db::table("workspaces")
                .filter(col("id").eq(workspace_id))
                .filter(col("archived_at").is_not_null())
                .exists()
                .await?
        );
        Ok::<_, laravel::Error>(())
    })
    .await?;

    // Subsequent feedback submissions must be rejected cleanly with 403.
    app.post(format!("/api/feedback/{}", project.id))
        .header("origin", TEST_ORIGIN)
        .json(json!({ "message": "Rejected after archival", "category": "bug" }))
        .await
        .assert_status(403);

    app.scope(async || {
        assert!(
            !db::table("feedbacks")
                .filter(col("project_id").eq(project.id))
                .exists()
                .await?
        );
        cleanup_workspace_and_users(workspace_id, &[owner.id]).await
    })
    .await
}

#[tokio::test]
async fn workspace_settings_reads_do_not_acquire_row_locks_on_workspaces() -> laravel::Result<()> {
    let app = concurrent_postgres_app();
    if !ensure_postgres_migrated(&app).await? {
        return Ok(());
    }

    let slug = unique_slug("pg-settings-nonlocking");
    let (owner, colleague, workspace_id) = app
        .scope(async || {
            let owner = User::factory().create().await?;
            let colleague = User::factory().create().await?;
            let workspace_id = create_workspace(&slug, &owner).await?;
            db::table("workspace_memberships")
                .insert(values! { workspace_id: workspace_id, user_id: colleague.id, role: "member" })
                .await?;
            Ok::<_, laravel::Error>((owner, colleague, workspace_id))
        })
        .await?;

    let (locked_tx, locked_rx) = oneshot::channel::<()>();
    let (release_tx, release_rx) = oneshot::channel::<()>();
    let holder_app = app.clone();
    let exclusive_lock_holder = tokio::spawn(async move {
        holder_app
            .scope(async || {
                db::transaction(async move |tx| {
                    let row = tx
                        .query("SELECT id FROM workspaces WHERE id = $1 FOR UPDATE")
                        .bind(workspace_id)
                        .scalar::<u64>()
                        .await?;
                    assert_eq!(row, Some(workspace_id));
                    let _ = locked_tx.send(());
                    let _ = release_rx.await;
                    Ok(())
                })
                .await
            })
            .await
    });

    locked_rx.await.map_err(|_| laravel::abort(500))?;

    // Because `FOR UPDATE` conflicts with `FOR UPDATE`, `FOR NO KEY UPDATE`, `FOR SHARE`, and
    // `FOR KEY SHARE`, completing `GET /w/{slug}/settings` while `FOR UPDATE` is held proves
    // the settings/people read path acquires no row lock on `workspaces`.
    let response = tokio::time::timeout(
        Duration::from_secs(5),
        app.get(format!("/w/{slug}/settings")).acting_as(&owner),
    )
    .await
    .map_err(|_| laravel::abort(500))?;

    response
        .assert_ok()
        .assert_inertia()
        .component("Workspaces/Settings")
        .has("members.0")
        .has("members.1");

    let _ = release_tx.send(());
    exclusive_lock_holder.await.map_err(|_| laravel::abort(500))??;

    app.scope(async || cleanup_workspace_and_users(workspace_id, &[owner.id, colleague.id]).await)
        .await
}
