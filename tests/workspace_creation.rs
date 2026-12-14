use app::models::User;
use laravel::db::{self, values};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn workspace_creation_is_disabled_without_an_explicit_operator(app: Application) -> laravel::Result<()> {
    let account = User::factory().create().await?;
    app.post("/workspaces")
        .acting_as(&account)
        .form([("name", "Not provisioned"), ("slug", "not-provisioned")])
        .await
        .assert_not_found();
    app.assert_database_missing("workspaces", json!({ "slug": "not-provisioned" }))
        .await;
    Ok(())
}

#[laravel::test]
async fn only_the_selected_beta_account_can_create_and_owns_the_new_workspace() -> laravel::Result<()> {
    // PostgreSQL sequences are not reset by concurrent test transactions.
    const OPERATOR_ID: u64 = 730_001;
    let app = app::testing::configure()
        .with_env("WORKSPACE_CREATOR_USER_ID", OPERATOR_ID.to_string())
        .create();
    app.scope(async || {
        let operator = create!(User {
            id: OPERATOR_ID,
            name: "Beta operator",
            email: "workspace-operator@example.test",
            password: "synthetic-password",
        })
        .await?;
        let other_owner = User::factory().create().await?;
        let other_workspace = db::table("workspaces")
            .insert_get_id(values! { name: "Other", slug: "other-space" }, "id")
            .await?;
        db::table("workspace_memberships")
            .insert(values! { workspace_id: other_workspace, user_id: other_owner.id, role: "owner" })
            .await?;

        app.get("/workspaces/new")
            .acting_as(&other_owner)
            .await
            .assert_not_found();
        app.post("/workspaces")
            .acting_as(&other_owner)
            .form([("name", "Unauthorized"), ("slug", "not-allowed")])
            .await
            .assert_not_found();
        app.assert_database_missing("workspaces", json!({ "slug": "not-allowed" }))
            .await;
        app.get("/workspaces/new")
            .acting_as(&operator)
            .await
            .assert_inertia()
            .component("Workspaces/Create");
        app.post("/workspaces")
            .acting_as(&operator)
            .form([("name", "Beta space"), ("slug", "beta-space")])
            .await
            .assert_redirect_to("/w/beta-space/dashboard");
        let id = db::table("workspaces")
            .filter(db::col("slug").eq("beta-space"))
            .value::<u64>("id")
            .await?
            .expect("workspace was created");
        app.assert_database_has(
            "workspace_memberships",
            json!({ "workspace_id": id, "user_id": operator.id, "role": "owner" }),
        )
        .await;
        app.get("/w/beta-space/dashboard")
            .acting_as(&other_owner)
            .await
            .assert_not_found();
        app.post("/workspaces")
            .acting_as(&operator)
            .from("/workspaces/new")
            .form([("name", "Duplicate"), ("slug", "beta-space")])
            .await
            .assert_redirect_to("/workspaces/new");
        app.assert_database_missing("workspaces", json!({ "name": "Duplicate" }))
            .await;
        Ok(())
    })
    .await
}
