use app::jobs::SendWorkspaceInvitation;
use app::models::User;
use laravel::config::queue::ConnectionConfig;
use laravel::db::{self, col, values};
use laravel::http::client;
use laravel::mail::{self, Message};
use laravel::queue;
use laravel::testing::prelude::*;

fn invitations_enabled() -> Application {
    app::testing::configure()
        .with_env("WORKSPACE_INVITATIONS_ENABLED", "true")
        .with_env("QUEUE_CONNECTION", "database")
        .with_env("APP_URL", "https://margindrop.example")
        .with_env("RESEND_API_KEY", "re_synthetic_test")
        .create()
}

fn invitations_without_https() -> Application {
    app::testing::configure()
        .with_env("WORKSPACE_INVITATIONS_ENABLED", "true")
        .with_env("QUEUE_CONNECTION", "database")
        .with_env("APP_URL", "http://insecure.example")
        .create()
}

fn unsafe_inline_queue() -> Application {
    app::testing::configure()
        .with_env("WORKSPACE_INVITATIONS_ENABLED", "true")
        .with_env("QUEUE_CONNECTION", "database")
        .with_config(|cfg, _| {
            cfg.queue.add_connection("database", ConnectionConfig::Sync);
        })
        .create()
}

async fn work(app: &Application) {
    tokio::time::timeout(
        std::time::Duration::from_secs(30),
        app.command("queue:work database --stop-when-empty"),
    )
    .await
    .expect("database worker should drain available jobs")
    .assert_successful();
}

async fn invite_id(email: &str) -> laravel::Result<u64> {
    Ok(db::table("workspace_invitations")
        .filter(col("email").eq(email))
        .value::<u64>("id")
        .await?
        .expect("invitation exists"))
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
        .assert_status(202)
        .assert_header("cache-control", "no-store");
    mail.assert_nothing_sent();
    let id = invite_id("visitor@example.test").await?;
    let payload: String = db::table("jobs").value("payload").await?.expect("queued job");
    let envelope: serde_json::Value = serde_json::from_str(&payload)?;
    assert_eq!(envelope["data"], json!({ "invitation_id": id }));
    assert!(!payload.contains("visitor@example.test"));
    app.get("/w/legacy/invitations")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("invitations.0.state", "queued");
    // Duplicate work availability is harmless: two jobs still generate only one mail.
    queue::dispatch(SendWorkspaceInvitation { invitation_id: id })
        .on_connection("database")
        .await?;
    work(&app).await;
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
    let accepted = app.post("/invitations/accept").json(payload.clone()).await;
    accepted.assert_ok().assert_json_path("next", "/login");
    app.post("/invitations/accept").json(payload).await.assert_status(422);
    let login = app
        .post("/login")
        .with_cookies_from(&accepted)
        .from("/login")
        .form([
            ("email", "visitor@example.test"),
            ("password", "synthetic-password-for-test"),
        ])
        .await;
    login.assert_redirect_to("/dashboard");
    app.get("/dashboard")
        .with_cookies_from(&login)
        .await
        .assert_redirect_to("/w/legacy/dashboard");
    let account = User::first_where(User::email.eq("visitor@example.test"))
        .await?
        .unwrap();
    app.assert_database_has(
        "workspace_memberships",
        json!({ "user_id": account.id, "workspace_id": workspace_id, "role": "member" }),
    )
    .await;
    let owned_workspaces = db::table("workspace_memberships")
        .filter(col("user_id").eq(account.id))
        .filter(col("role").eq("owner"))
        .count()
        .await?;
    assert_eq!(
        owned_workspaces, 1,
        "new invitees receive exactly one personal workspace"
    );
    let personal_id = db::table("personal_workspaces")
        .filter(col("user_id").eq(account.id))
        .value::<u64>("workspace_id")
        .await?
        .expect("one personal workspace");
    assert_ne!(personal_id, workspace_id);
    let slug = db::table("workspaces")
        .filter(col("id").eq(personal_id))
        .value::<String>("slug")
        .await?
        .expect("personal workspace slug");
    app.get(&format!("/w/{slug}/dashboard"))
        .acting_as(&account)
        .await
        .assert_ok();
    app.get(&format!("/w/{slug}/dashboard"))
        .acting_as(&owner)
        .await
        .assert_not_found();
    app.get(&format!("/w/{slug}/invitations"))
        .acting_as(&account)
        .await
        .assert_not_found();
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
        .assert_status(202);
    work(&app).await;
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
        .assert_status(202);
    mail.assert_nothing_sent();
    work(&app).await;
    mail.assert_nothing_sent();
    let revoked = db::table("workspace_invitations")
        .filter(col("email").eq("unsent@example.test"))
        .filter(col("revoked_at").is_not_null())
        .exists()
        .await?;
    assert!(revoked);
    Ok(())
}

#[laravel::test(app = invitations_enabled)]
async fn owner_can_recover_dispatch_and_cancel_before_worker_claims(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let mail = mail::fake();
    for _ in 0..2 {
        app.post("/w/legacy/invitations")
            .acting_as(&owner)
            .json(json!({ "email": "queued@example.test" }))
            .await
            .assert_status(202);
        assert_eq!(db::table("workspace_invitations").count().await?, 1);
        assert_eq!(db::table("jobs").count().await?, 1);
        // Simulate an interrupted dispatch while the durable invitation request survives.
        db::table("jobs").delete().await?;
    }
    app.post("/w/legacy/invitations")
        .acting_as(&owner)
        .json(json!({ "email": "queued@example.test" }))
        .await
        .assert_status(202);
    let id = invite_id("queued@example.test").await?;
    app.delete(format!("/w/legacy/invitations/{id}"))
        .acting_as(&owner)
        .await
        .assert_no_content();
    work(&app).await;
    mail.assert_nothing_sent();
    Ok(())
}

#[laravel::test(app = invitations_enabled)]
async fn repeated_delivery_never_resends_after_an_uncertain_provider_response(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let http = client::fake()
        .with("api.resend.com/emails", client::sequence().push(503))
        .prevent_stray_requests();
    app.post("/w/legacy/invitations")
        .acting_as(&owner)
        .json(json!({ "email": "uncertain@example.test" }))
        .await
        .assert_status(202);
    http.assert_nothing_sent();
    work(&app).await;
    http.assert_sent_count(1);
    let id = invite_id("uncertain@example.test").await?;
    queue::dispatch(SendWorkspaceInvitation { invitation_id: id })
        .on_connection("database")
        .await?;
    work(&app).await;
    http.assert_sent_count(1);
    app.get("/w/legacy/invitations")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("invitations.0.state", "unconfirmed");
    assert!(
        db::table("workspace_invitations")
            .filter(col("id").eq(id))
            .filter(col("revoked_at").is_not_null())
            .exists()
            .await?
    );
    Ok(())
}

#[laravel::test(app = unsafe_inline_queue)]
async fn invite_routes_refuse_a_queue_configured_to_run_inline(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let mail = mail::fake();
    app.post("/w/legacy/invitations")
        .acting_as(&owner)
        .json(json!({ "email": "inline@example.test" }))
        .await
        .assert_status(503)
        .assert_json_path("code", "queue-unavailable");
    mail.assert_nothing_sent();
    assert_eq!(db::table("workspace_invitations").count().await?, 0);
    Ok(())
}

#[laravel::test(app = invitations_enabled)]
async fn abandoned_claim_is_closed_without_restarting_provider_io(app: Application) -> laravel::Result<()> {
    use laravel::time::{Dates, ToSpan};
    let owner = app::testing::legacy_owner().await?;
    let mail = mail::fake();
    app.post("/w/legacy/invitations")
        .acting_as(&owner)
        .json(json!({ "email": "abandoned@example.test" }))
        .await
        .assert_status(202);
    let id = invite_id("abandoned@example.test").await?;
    db::table("workspace_invitations")
        .filter(col("id").eq(id))
        .update(values! {
            delivery_state: "sending",
            updated_at: laravel::now().minus(3.minutes()).timestamp(),
        })
        .await?;
    work(&app).await;
    mail.assert_nothing_sent();
    app.get("/w/legacy/invitations")
        .acting_as(&owner)
        .await
        .assert_inertia()
        .equals("invitations.0.state", "unconfirmed");
    assert!(
        db::table("workspace_invitations")
            .filter(col("id").eq(id))
            .filter(col("revoked_at").is_not_null())
            .exists()
            .await?
    );
    Ok(())
}
