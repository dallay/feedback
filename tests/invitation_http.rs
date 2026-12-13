use app::models::User;
use laravel::db::{self, col, values};
use laravel::mail::{self, Message};
use laravel::testing::prelude::*;

fn invitations_enabled() -> Application {
    app::testing::configure()
        .with_env("WORKSPACE_INVITATIONS_ENABLED", "true")
        .with_env("APP_URL", "https://margindrop.example")
        .create()
}

fn invitations_without_https() -> Application {
    app::testing::configure()
        .with_env("WORKSPACE_INVITATIONS_ENABLED", "true")
        .with_env("APP_URL", "http://insecure.example")
        .create()
}

#[laravel::test]
async fn disabled_invitation_routes_do_not_expose_a_form_or_send(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let mail = mail::fake();
    app.get("/invitations/accept").await.assert_not_found();
    app.post("/invitations/accept").json(json!({})).await.assert_not_found();
    app.get("/w/legacy/invitations")
        .acting_as(&owner)
        .await
        .assert_not_found();
    app.post("/w/legacy/invitations")
        .acting_as(&owner)
        .json(json!({ "email": "visitor@example.test" }))
        .await
        .assert_not_found();
    mail.assert_nothing_sent();
    assert_eq!(db::table("workspace_invitations").count().await?, 0);
    Ok(())
}

#[laravel::test(app = invitations_enabled)]
async fn owner_sends_only_to_the_invited_mailbox_and_recipient_enrolls_once(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let member = User::factory().create().await?;
    let workspace_id = app::testing::legacy_project()
        .await?
        .workspace_id
        .expect("legacy workspace");
    db::table("workspace_memberships")
        .insert(values! { workspace_id: workspace_id, user_id: member.id, role: "member" })
        .await?;
    let mail = mail::fake();
    app.get("/workspaces")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("invitationWorkspaces.0", "legacy");
    app.get("/workspaces")
        .acting_as(&member)
        .await
        .assert_inertia()
        .missing("invitationWorkspaces.0");
    app.post("/w/legacy/invitations")
        .acting_as(&member)
        .json(json!({ "email": "visitor@example.test" }))
        .await
        .assert_not_found();
    mail.assert_nothing_sent();

    app.post("/w/legacy/invitations")
        .acting_as(&owner)
        .header("host", "untrusted.example")
        .json(json!({ "email": "VISITOR@example.test" }))
        .await
        .assert_no_content()
        .assert_header("cache-control", "no-store");
    let sent = mail.sent::<Message>();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].to().len(), 1);
    assert_eq!(sent[0].to()[0].email(), "visitor@example.test");
    let link = sent[0]
        .text()
        .unwrap()
        .lines()
        .find(|line| line.starts_with("https://"))
        .unwrap();
    let url = url::Url::parse(link).unwrap();
    assert_eq!(url.host_str(), Some("margindrop.example"));
    assert_eq!(url.path(), "/invitations/accept");
    assert!(url.query().is_none());
    let token = url.fragment().unwrap();
    assert_eq!(token.len(), 64);

    app.get("/w/legacy/invitations")
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_dont_see(token)
        .assert_inertia()
        .equals("invitations.0.email", "visitor@example.test")
        .equals("invitations.0.state", "pending")
        .missing("invitations.0.token_digest");
    app.get("/invitations/accept")
        .await
        .assert_ok()
        .assert_header("referrer-policy", "no-referrer")
        .assert_header("cache-control", "no-store")
        .assert_dont_see(token);
    assert!(
        User::first_where(User::email.eq("visitor@example.test"))
            .await?
            .is_none()
    );

    let payload = json!({ "token": token, "name": "Invited visitor", "password": "synthetic-password-for-test", "email": "ignored@example.test" });
    app.post("/invitations/accept")
        .json(payload.clone())
        .await
        .assert_ok()
        .assert_json_path("next", "/login");
    app.post("/invitations/accept").json(payload).await.assert_status(422);
    let account = User::first_where(User::email.eq("visitor@example.test"))
        .await?
        .unwrap();
    app.assert_database_has(
        "workspace_memberships",
        json!({ "user_id": account.id, "workspace_id": workspace_id, "role": "member" }),
    )
    .await;
    assert!(account.email_verified_at.is_some());
    assert!(
        User::first_where(User::email.eq("ignored@example.test"))
            .await?
            .is_none()
    );
    mail.assert_sent_times::<Message>(1);
    Ok(())
}

#[laravel::test(app = invitations_enabled)]
async fn owner_can_revoke_pending_invites_through_http(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let mail = mail::fake();
    app.post("/w/legacy/invitations")
        .acting_as(&owner)
        .json(json!({ "email": "revoked@example.test" }))
        .await
        .assert_no_content();
    let id = db::table("workspace_invitations")
        .filter(col("email").eq("revoked@example.test"))
        .value::<u64>("id")
        .await?
        .unwrap();
    let sent = mail.sent::<Message>();
    let token = sent[0]
        .text()
        .unwrap()
        .lines()
        .find_map(|line| line.strip_prefix("https://margindrop.example/invitations/accept#"))
        .unwrap();
    app.delete(format!("/w/legacy/invitations/{id}"))
        .acting_as(&owner)
        .await
        .assert_no_content();
    app.post("/invitations/accept")
        .json(json!({ "token": token, "name": "Revoked", "password": "synthetic-password-for-test" }))
        .await
        .assert_status(422);
    assert!(
        User::first_where(User::email.eq("revoked@example.test"))
            .await?
            .is_none()
    );
    Ok(())
}

#[laravel::test(app = invitations_without_https)]
async fn delivery_without_a_trusted_https_url_revokes_the_invite_and_never_sends(
    app: Application,
) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let mail = mail::fake();
    app.post("/w/legacy/invitations")
        .acting_as(&owner)
        .json(json!({ "email": "unsent@example.test" }))
        .await
        .assert_status(503)
        .assert_json_path("code", "delivery-unavailable");
    mail.assert_nothing_sent();
    let revoked = db::table("workspace_invitations")
        .filter(col("email").eq("unsent@example.test"))
        .filter(col("revoked_at").is_not_null())
        .exists()
        .await?;
    assert!(revoked);
    Ok(())
}
