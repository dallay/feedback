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
