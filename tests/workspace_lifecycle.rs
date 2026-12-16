use app::models::{Project, User};
use laravel::db::{self, col, values};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn workspace(slug: &str, owner: u64) -> laravel::Result<u64> {
    let id = db::table("workspaces")
        .insert_get_id(values! { name: "Team", slug: slug }, "id")
        .await?;
    db::table("workspace_memberships")
        .insert(values! { workspace_id: id, user_id: owner, role: "owner" })
        .await?;
    u64::try_from(id).map_err(|_| laravel::abort(500))
}

async fn member(workspace: u64, user: u64) -> laravel::Result<()> {
    db::table("workspace_memberships")
        .insert(values! { workspace_id: workspace, user_id: user, role: "member" })
        .await?;
    Ok(())
}

#[laravel::test]
async fn sole_owner_leaves_into_recoverable_archive(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let id = workspace("archive-test", owner.id).await?;
    let project = create!(Project {
        name: "Preserved",
        workspace_id: Some(id)
    })
    .await?;

    app.post("/w/archive-test/settings/leave")
        .acting_as(&owner)
        .json(json!({}))
        .await
        .assert_ok();
    app.assert_database_missing("workspace_memberships", json!({"workspace_id": id}))
        .await;
    app.assert_database_has("projects", json!({"id": project.id})).await;
    assert!(
        db::table("workspaces")
            .filter(col("id").eq(id))
            .filter(col("archived_at").is_not_null())
            .exists()
            .await?
    );
    app.get("/w/archive-test/dashboard")
        .acting_as(&owner)
        .await
        .assert_not_found();
    app.post("/workspaces/archived/archive-test/restore")
        .acting_as(&stranger)
        .json(json!({}))
        .await
        .assert_not_found();
    app.post("/workspaces/archived/archive-test/restore")
        .acting_as(&owner)
        .json(json!({}))
        .await
        .assert_ok();
    app.assert_database_has(
        "workspace_memberships",
        json!({"workspace_id": id, "user_id": owner.id, "role": "owner"}),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn last_owner_must_transfer_when_team_remains(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let colleague = User::factory().create().await?;
    let id = workspace("transfer-test", owner.id).await?;
    member(id, colleague.id).await?;

    app.post("/w/transfer-test/settings/leave")
        .acting_as(&owner)
        .json(json!({}))
        .await
        .assert_status(409);
    app.post("/w/transfer-test/settings/delete")
        .acting_as(&owner)
        .json(json!({"password": "password"}))
        .await
        .assert_status(409);
    app.post("/w/transfer-test/settings/members/transfer")
        .acting_as(&colleague)
        .json(json!({"userId": owner.id.to_string()}))
        .await
        .assert_not_found();
    app.post("/w/transfer-test/settings/members/transfer")
        .acting_as(&owner)
        .json(json!({"userId": colleague.id.to_string()}))
        .await
        .assert_ok();
    app.post("/w/transfer-test/settings/leave")
        .acting_as(&owner)
        .json(json!({}))
        .await
        .assert_ok();
    app.assert_database_has(
        "workspace_memberships",
        json!({"workspace_id": id, "user_id": colleague.id, "role": "owner"}),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn permanent_delete_needs_password_and_does_not_touch_other_tenants(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let id = workspace("purge-test", owner.id).await?;
    let other = workspace("keep-test", owner.id).await?;
    let project = create!(Project {
        name: "Erased",
        workspace_id: Some(id)
    })
    .await?;
    let preserved = create!(Project {
        name: "Preserved",
        workspace_id: Some(other)
    })
    .await?;

    app.post("/w/purge-test/settings/delete")
        .acting_as(&owner)
        .json(json!({"password": "incorrect"}))
        .await
        .assert_status(422);
    app.assert_database_has("projects", json!({"id": project.id})).await;
    app.post("/w/purge-test/settings/delete")
        .acting_as(&owner)
        .json(json!({"password": "password"}))
        .await
        .assert_ok();
    app.assert_database_missing("workspaces", json!({"id": id})).await;
    app.assert_database_missing("projects", json!({"id": project.id})).await;
    app.assert_database_has("projects", json!({"id": preserved.id})).await;
    app.assert_database_has("users", json!({"id": owner.id})).await;
    Ok(())
}

#[laravel::test]
async fn owners_can_rename_and_remove_members_but_cannot_manage_another_team(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let other_owner = User::factory().create().await?;
    let colleague = User::factory().create().await?;
    let id = workspace("private-settings", owner.id).await?;
    let other = workspace("other-settings", other_owner.id).await?;
    member(id, colleague.id).await?;
    member(other, colleague.id).await?;

    app.get("/w/private-settings/settings")
        .acting_as(&other_owner)
        .await
        .assert_not_found();
    app.post("/w/private-settings/settings/rename")
        .acting_as(&colleague)
        .json(json!({"name": "Unauthorized"}))
        .await
        .assert_not_found();
    app.post("/w/private-settings/settings/rename")
        .acting_as(&owner)
        .json(json!({"name": "  Renamed  "}))
        .await
        .assert_ok();
    app.assert_database_has(
        "workspaces",
        json!({"id": id, "name": "Renamed", "slug": "private-settings"}),
    )
    .await;
    app.post("/w/private-settings/settings/members/remove")
        .acting_as(&owner)
        .json(json!({"userId": colleague.id.to_string()}))
        .await
        .assert_ok();
    app.assert_database_missing(
        "workspace_memberships",
        json!({"workspace_id": id, "user_id": colleague.id}),
    )
    .await;
    app.assert_database_has(
        "workspace_memberships",
        json!({"workspace_id": other, "user_id": colleague.id}),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn restoration_does_not_revive_previous_invitations(app: Application) -> laravel::Result<()> {
    use app::workspace_invitations::{
        application,
        laravel_adapter::{LaravelInvitationStore, OsInvitationTokens},
    };

    let owner = User::factory().create().await?;
    let invitee = User::factory().create().await?;
    let id = workspace("invitation-archive", owner.id).await?;
    let token = application::issue(
        &LaravelInvitationStore,
        &OsInvitationTokens,
        owner.id,
        id,
        &invitee.email,
    )
    .await?
    .ok_or_else(|| laravel::abort(500))?;
    app.post("/w/invitation-archive/settings/leave")
        .acting_as(&owner)
        .json(json!({}))
        .await
        .assert_ok();
    app.post("/workspaces/archived/invitation-archive/restore")
        .acting_as(&owner)
        .json(json!({}))
        .await
        .assert_ok();
    assert!(
        application::accept(&LaravelInvitationStore, invitee.id, token.as_secret().to_owned())
            .await?
            .is_none()
    );
    app.assert_database_missing(
        "workspace_memberships",
        json!({"workspace_id": id, "user_id": invitee.id}),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn inconsistent_tenant_labels_block_purge_without_removing_membership(app: Application) -> laravel::Result<()> {
    use app::models::Feedback;

    let owner = User::factory().create().await?;
    let id = workspace("inconsistent-source", owner.id).await?;
    let unrelated = workspace("inconsistent-target", owner.id).await?;
    let project = create!(Project {
        name: "Project with inconsistent child",
        workspace_id: Some(id)
    })
    .await?;
    let feedback = create!(Feedback {
        project_id: project.id,
        workspace_id: Some(unrelated),
        message: "Synthetic mismatched workspace label",
        status: "new",
    })
    .await?;

    app.post("/w/inconsistent-source/settings/delete")
        .acting_as(&owner)
        .json(json!({"password": "password"}))
        .await
        .assert_status(409);
    app.assert_database_has(
        "workspace_memberships",
        json!({"workspace_id": id, "user_id": owner.id}),
    )
    .await;
    app.assert_database_has("feedbacks", json!({"id": feedback.id, "workspace_id": unrelated}))
        .await;
    Ok(())
}
