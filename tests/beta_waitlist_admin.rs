use app::models::User;
use laravel::db::{self, col, values};
use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

const OPERATOR: u64 = 730_051;
const HOST: &str = "feedback.profiletailors.com/api/beta-waitlist-admin";

fn configured() -> Application {
    app::testing::configure()
        .with_env("WORKSPACE_CREATOR_USER_ID", OPERATOR.to_string())
        .with_env("BETA_WAITLIST_ADMIN_TOKEN", "synthetic-only-not-a-real-secret-48994")
        .with_env("WORKSPACE_INVITATIONS_ENABLED", "true")
        .with_env("QUEUE_CONNECTION", "database")
        .create()
}

#[laravel::test(app = configured)]
async fn restricts_the_waitlist_to_the_platform_operator(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let operator = create!(User {
        id: OPERATOR,
        name: "Beta operator",
        email: "beta-operator@example.test",
        password: "synthetic-password",
    })
    .await?;
    let http = client::fake()
        .with(
            HOST,
            client::response().json(json!({
                "rows": [],
                "counts": { "pending": 0, "queued": 0, "inviting": 0, "discarded": 0 },
                "truncated": false,
            })),
        )
        .prevent_stray_requests();
    app.get("/beta-waitlist").acting_as(&owner).await.assert_not_found();
    app.post("/beta-waitlist/search")
        .acting_as(&owner)
        .json(json!({}))
        .await
        .assert_not_found();
    http.assert_nothing_sent();
    app.get("/beta-waitlist")
        .acting_as(&operator)
        .await
        .assert_ok()
        .assert_header("cache-control", "no-store")
        .assert_inertia()
        .component("Workspaces/BetaWaitlist");
    app.post("/beta-waitlist/search")
        .acting_as(&operator)
        .json(json!({ "state": "unknown" }))
        .await
        .assert_status(422);
    http.assert_nothing_sent();
    app.post("/beta-waitlist/search")
        .acting_as(&operator)
        .json(json!({ "query": "example", "state": "pending" }))
        .await
        .assert_ok()
        .assert_header("cache-control", "no-store");
    http.assert_sent_count(1);
    Ok(())
}

#[laravel::test(app = configured)]
async fn only_an_owned_workspace_can_receive_a_waitlist_invitation(app: Application) -> laravel::Result<()> {
    let operator = create!(User {
        id: OPERATOR,
        name: "Beta operator",
        email: "beta-operator@example.test",
        password: "synthetic-password",
    })
    .await?;
    let workspace = db::table("workspaces")
        .insert_get_id(values! { name: "Pilot", slug: "beta-pilot" }, "id")
        .await?;
    db::table("workspace_memberships")
        .insert(values! { workspace_id: workspace, user_id: operator.id, role: "owner" })
        .await?;
    let http = client::fake()
        .with(HOST, client::sequence().push(204).push(503).push(204).push(204))
        .prevent_stray_requests();
    let email = "candidate@example.test";
    app.post("/beta-waitlist/invite")
        .acting_as(&operator)
        .json(json!({"email": email, "workspace": "legacy", "requested_at": "1798000000"}))
        .await
        .assert_not_found();
    http.assert_nothing_sent();
    app.post("/beta-waitlist/invite")
        .acting_as(&operator)
        .json(json!({"email": email, "workspace": "beta-pilot", "requested_at": "1798000000"}))
        .await
        .assert_status(503);
    // The first invite may already be accepted even while its inbox claim
    // remains unfinished due to a failed completion request.
    db::table("workspace_invitations")
        .filter(col("email").eq(email))
        .update(values! { accepted_at: laravel::now().timestamp(), delivery_state: "sent" })
        .await?;
    app.post("/beta-waitlist/invite")
        .acting_as(&operator)
        .json(json!({"email": email, "workspace": "beta-pilot", "requested_at": "1798000000"}))
        .await
        .assert_status(202);
    http.assert_sent_count(4);
    assert_eq!(
        db::table("workspace_invitations")
            .filter(col("email").eq(email))
            .count()
            .await?,
        1
    );
    Ok(())
}

#[laravel::test(app = configured)]
async fn can_discard_a_stored_address_that_cannot_receive_an_invite(app: Application) -> laravel::Result<()> {
    let operator = create!(User {
        id: OPERATOR,
        name: "Beta operator",
        email: "beta-operator@example.test",
        password: "synthetic-password",
    })
    .await?;
    let http = client::fake()
        .with(HOST, client::sequence().push(204))
        .prevent_stray_requests();
    let email = format!("{}@example.test", "a".repeat(65));
    app.post("/beta-waitlist/discard")
        .acting_as(&operator)
        .json(json!({"email": email}))
        .await
        .assert_status(204);
    http.assert_sent_count(1);
    Ok(())
}

#[laravel::test]
async fn the_panel_stays_off_without_an_admin_capability(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let http = client::fake().prevent_stray_requests();
    app.get("/workspaces")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("canManageBeta", false);
    app.get("/beta-waitlist").acting_as(&owner).await.assert_not_found();
    http.assert_nothing_sent();
    Ok(())
}
