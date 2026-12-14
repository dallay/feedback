use app::models::User;
use laravel::db::{self, values};
use laravel::testing::prelude::*;

async fn workspace(name: &str, slug: &str) -> laravel::Result<i64> {
    db::table("workspaces")
        .insert_get_id(values! { "name": name, "slug": slug }, "id")
        .await
}

async fn membership(workspace_id: i64, user_id: u64, role: &str) -> laravel::Result<u64> {
    db::table("workspace_memberships")
        .insert(values! { "workspace_id": workspace_id, "user_id": user_id, "role": role })
        .await
}

#[laravel::test]
async fn one_user_can_have_independent_memberships_in_two_workspaces(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let north = workspace("North", "north").await?;
    let south = workspace("South", "south").await?;
    membership(north, user.id, "owner").await?;
    membership(south, user.id, "member").await?;

    app.assert_database_has(
        "workspace_memberships",
        json!({ "workspace_id": north, "user_id": user.id, "role": "owner" }),
    )
    .await;
    app.assert_database_has(
        "workspace_memberships",
        json!({ "workspace_id": south, "user_id": user.id, "role": "member" }),
    )
    .await;

    Ok(())
}

#[laravel::test]
async fn a_workspace_slug_cannot_be_reused(_app: Application) -> laravel::Result<()> {
    workspace("Acme", "acme").await?;
    let error = workspace("Another Acme", "acme").await.unwrap_err();
    assert!(db::is_unique_violation(&error), "{error:?}");
    Ok(())
}

#[laravel::test]
async fn duplicate_membership_cannot_overwrite_a_role(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let workspace_id = workspace("Acme", "acme").await?;
    membership(workspace_id, user.id, "member").await?;
    let error = membership(workspace_id, user.id, "owner").await.unwrap_err();
    assert!(db::is_unique_violation(&error), "{error:?}");
    Ok(())
}

#[laravel::test]
async fn an_unknown_role_is_rejected(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let workspace_id = workspace("Acme", "acme").await?;
    let error = membership(workspace_id, user.id, "unknown").await.unwrap_err();
    assert!(db::is_check_violation(&error), "{error:?}");
    Ok(())
}

#[path = "../database/migrations/2026_12_13_173000_label_feedback_records_with_workspace.rs"]
pub mod workspace_labels;

#[laravel::test]
async fn old_writes_are_backfilled_without_guessing_an_unassigned_workspace(app: Application) -> laravel::Result<()> {
    use app::models::{Feedback, FeedbackNote, FeedbackReply, FeedbackStatusEvent, Project, ProjectOrigin};
    use laravel::model::create;

    let assigned = app::testing::legacy_project().await?;
    let unassigned = Project::factory().create().await?;
    let origin = create!(ProjectOrigin {
        project_id: assigned.id,
        origin: "https://legacy.example.test",
    })
    .await?;
    let report = create!(Feedback {
        project_id: assigned.id,
        message: "Old report",
        status: "new"
    })
    .await?;
    let note = create!(FeedbackNote {
        feedback_id: report.id,
        body: "Old note"
    })
    .await?;
    let event = create!(FeedbackStatusEvent {
        feedback_id: report.id,
        previous_status: "new",
        new_status: "resolved",
    })
    .await?;
    let reply = create!(FeedbackReply {
        feedback_id: report.id,
        idempotency_key: "legacy-job",
        to_email: "visitor@example.test",
        subject: "Old subject",
        body: "Old reply",
        status: "queued",
        delivery_attempts: 0,
    })
    .await?;
    let orphan = create!(Feedback {
        project_id: unassigned.id,
        message: "Unassigned report",
        status: "new"
    })
    .await?;
    assert_eq!(report.workspace_id, None);
    assert_eq!(reply.workspace_id, None);

    for _ in 0..2 {
        db::transaction(async |tx| workspace_labels::backfill(tx).await).await?;
    }
    for (table, id) in [
        ("project_origins", origin.id),
        ("feedbacks", report.id),
        ("feedback_notes", note.id),
        ("feedback_status_events", event.id),
        ("feedback_replies", reply.id),
    ] {
        app.assert_database_has(table, json!({ "id": id, "workspace_id": assigned.workspace_id }))
            .await;
    }
    app.assert_database_has("feedbacks", json!({ "id": orphan.id, "workspace_id": null }))
        .await;
    app.assert_database_has("feedback_replies", json!({ "id": reply.id, "status": "queued" }))
        .await;
    Ok(())
}
