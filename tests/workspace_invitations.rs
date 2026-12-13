use app::models::User;
use app::workspace_invitations::application::{accept, enroll, issue, prepare_mailbox_invitation, revoke};
use app::workspace_invitations::laravel_adapter::{LaravelInvitationStore, OsInvitationTokens};
use laravel::db::{self, col, values};
use laravel::testing::prelude::*;

#[laravel::test]
async fn only_an_owner_can_issue_and_only_the_matching_verified_account_can_accept(
    app: Application,
) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let workspace_id = app::testing::legacy_project()
        .await?
        .workspace_id
        .expect("legacy workspace");
    let other_workspace = db::table("workspaces")
        .insert_get_id(values! { name: "Other", slug: "other" }, "id")
        .await? as u64;
    let member = User::factory().create().await?;
    db::table("workspace_memberships")
        .insert(values! { workspace_id: workspace_id, user_id: member.id, role: "member" })
        .await?;
    let recipient = User::factory()
        .unverified()
        .state(|user, _| user.email("invitee@example.test"))
        .create()
        .await?;
    let repo = LaravelInvitationStore;
    let tokens = OsInvitationTokens;

    assert!(
        issue(&repo, &tokens, member.id, workspace_id, &recipient.email)
            .await?
            .is_none()
    );
    assert!(
        issue(&repo, &tokens, owner.id, other_workspace, &recipient.email)
            .await?
            .is_none()
    );
    assert!(
        issue(&repo, &tokens, owner.id, workspace_id, "Name <invitee@example.test>")
            .await?
            .is_none()
    );
    assert_eq!(db::table("workspace_invitations").count().await?, 0);
    let token = issue(&repo, &tokens, owner.id, workspace_id, " Invitee@EXAMPLE.test ")
        .await?
        .expect("owner can invite");

    app.assert_database_has(
        "workspace_invitations",
        json!({ "workspace_id": workspace_id, "email": recipient.email, "token_digest": token.digest(), "accepted_at": null }),
    ).await;
    app.assert_database_missing("workspace_invitations", json!({ "token_digest": token.as_secret() }))
        .await;
    assert_eq!(accept(&repo, owner.id, token.as_secret().to_owned()).await?, None);
    assert_eq!(accept(&repo, recipient.id, token.as_secret().to_owned()).await?, None);
    db::table("users")
        .filter(col("id").eq(recipient.id))
        .update(values! { email_verified_at: laravel::now() })
        .await?;
    assert_eq!(
        accept(&repo, recipient.id, token.as_secret().to_owned()).await?,
        Some(workspace_id)
    );
    assert_eq!(accept(&repo, recipient.id, token.as_secret().to_owned()).await?, None);

    app.assert_database_has(
        "workspace_memberships",
        json!({ "workspace_id": workspace_id, "user_id": recipient.id, "role": "member" }),
    )
    .await;
    app.assert_database_missing(
        "workspace_memberships",
        json!({ "workspace_id": other_workspace, "user_id": recipient.id }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn expiry_is_exclusive_and_accepting_does_not_demote_an_existing_owner(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let workspace_id = app::testing::legacy_project()
        .await?
        .workspace_id
        .expect("legacy workspace");
    let recipient = User::factory().create().await?;
    let repo = LaravelInvitationStore;
    let tokens = OsInvitationTokens;
    app.travel_to("2026-12-13T20:00:00Z".parse::<laravel::time::Timestamp>().unwrap());
    let expiring = issue(&repo, &tokens, owner.id, workspace_id, &recipient.email)
        .await?
        .expect("valid invitation");
    app.travel_to("2026-12-14T20:00:00Z".parse::<laravel::time::Timestamp>().unwrap());
    assert_eq!(
        accept(&repo, recipient.id, expiring.as_secret().to_owned()).await?,
        None
    );
    app.assert_database_missing(
        "workspace_memberships",
        json!({ "workspace_id": workspace_id, "user_id": recipient.id }),
    )
    .await;
    app.assert_database_has(
        "workspace_invitations",
        json!({ "token_digest": expiring.digest(), "accepted_at": null }),
    )
    .await;

    let already_owner = issue(&repo, &tokens, owner.id, workspace_id, &owner.email)
        .await?
        .expect("valid invitation");
    assert_eq!(
        accept(&repo, owner.id, already_owner.as_secret().to_owned()).await?,
        Some(workspace_id)
    );
    app.assert_database_has(
        "workspace_memberships",
        json!({ "workspace_id": workspace_id, "user_id": owner.id, "role": "owner" }),
    )
    .await;
    Ok(())
}

#[laravel::test]
async fn invitation_routes_are_not_exposed(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    app.get("/invitations/accept").await.assert_not_found();
    app.post("/w/legacy/invitations")
        .acting_as(&owner)
        .from("/w/legacy/dashboard")
        .await
        .assert_not_found();
    Ok(())
}

#[laravel::test]
async fn membership_insert_failure_leaves_the_invitation_redeemable(app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let workspace_id = app::testing::legacy_project()
        .await?
        .workspace_id
        .expect("legacy workspace");
    let recipient = User::factory().create().await?;
    let repo = LaravelInvitationStore;
    let token = issue(&repo, &OsInvitationTokens, owner.id, workspace_id, &recipient.email)
        .await?
        .expect("valid invitation");

    let db = db::default_connection()?;
    let (enable, disable) = membership_insert_failure_sql(db.driver());
    db.query(enable).unprepared().await?;
    assert!(accept(&repo, recipient.id, token.as_secret().to_owned()).await.is_err());
    app.assert_database_has(
        "workspace_invitations",
        json!({ "token_digest": token.digest(), "accepted_at": null }),
    )
    .await;
    app.assert_database_missing(
        "workspace_memberships",
        json!({ "user_id": recipient.id, "workspace_id": workspace_id }),
    )
    .await;
    db.query(disable).unprepared().await?;
    assert_eq!(
        accept(&repo, recipient.id, token.as_secret().to_owned()).await?,
        Some(workspace_id)
    );
    Ok(())
}

fn membership_insert_failure_sql(driver: db::Driver) -> (&'static str, &'static str) {
    if driver == db::Driver::Postgres {
        (
            r"
            CREATE FUNCTION reject_test_membership() RETURNS trigger LANGUAGE plpgsql AS $$
            BEGIN
                RAISE EXCEPTION 'synthetic membership insert failure';
            END $$;
            CREATE TRIGGER reject_test_membership BEFORE INSERT ON workspace_memberships
            FOR EACH ROW EXECUTE FUNCTION reject_test_membership();
        ",
            "DROP TRIGGER reject_test_membership ON workspace_memberships",
        )
    } else {
        (
            r"
            CREATE TRIGGER reject_test_membership BEFORE INSERT ON workspace_memberships
            BEGIN
                SELECT RAISE(ABORT, 'synthetic membership insert failure');
            END;
        ",
            "DROP TRIGGER reject_test_membership",
        )
    }
}

const NEW_ACCOUNT_PASSWORD: &str = "synthetic-password-for-enrollment";

#[laravel::test]
async fn mailbox_enrollment_creates_only_the_invited_verified_member(_app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let workspace_id = app::testing::legacy_project()
        .await?
        .workspace_id
        .expect("legacy workspace");
    let store = LaravelInvitationStore;
    let token = prepare_mailbox_invitation(&store, &OsInvitationTokens, owner.id, workspace_id, "New@Example.test")
        .await?
        .expect("valid invitation");

    let ordinary = issue(&store, &OsInvitationTokens, owner.id, workspace_id, "new@example.test")
        .await?
        .expect("ordinary invite");
    assert_eq!(
        enroll(&store, ordinary.as_secret().to_owned(), "New", NEW_ACCOUNT_PASSWORD).await?,
        None
    );
    let use_token = || token.as_secret().to_owned();
    assert_eq!(enroll(&store, use_token(), "New", "short").await?, None);
    assert_eq!(
        enroll(&store, use_token(), " New account ", NEW_ACCOUNT_PASSWORD).await?,
        Some(workspace_id)
    );
    assert_eq!(
        enroll(&store, use_token(), "Second account", NEW_ACCOUNT_PASSWORD).await?,
        None
    );
    let account = User::first_where(User::email.eq("new@example.test"))
        .await?
        .expect("new account");
    assert_eq!(account.name, "New account");
    assert!(account.email_verified_at.is_some());
    assert_ne!(account.password.as_str(), NEW_ACCOUNT_PASSWORD);
    assert!(laravel::hash::check(NEW_ACCOUNT_PASSWORD, &account.password).await);
    let role = db::table("workspace_memberships")
        .filter(col("user_id").eq(account.id))
        .filter(col("workspace_id").eq(workspace_id))
        .value::<String>("role")
        .await?;
    assert_eq!(role.as_deref(), Some("member"));
    Ok(())
}

#[laravel::test]
async fn revocation_is_owner_scoped_and_blocks_both_acceptance_paths(_app: Application) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let workspace_id = app::testing::legacy_project()
        .await?
        .workspace_id
        .expect("legacy workspace");
    let existing = User::factory().create().await?;
    let other_workspace = db::table("workspaces")
        .insert_get_id(values! { name: "Other", slug: "other" }, "id")
        .await? as u64;
    let other_owner = User::factory().create().await?;
    db::table("workspace_memberships")
        .insert(values! { workspace_id: other_workspace, user_id: other_owner.id, role: "owner" })
        .await?;
    let store = LaravelInvitationStore;
    let token = issue(&store, &OsInvitationTokens, owner.id, workspace_id, &existing.email)
        .await?
        .expect("valid invitation");
    let id = db::table("workspace_invitations")
        .filter(col("token_digest").eq(token.digest()))
        .value::<u64>("id")
        .await?
        .expect("invitation ID");

    assert!(!revoke(&store, other_owner.id, workspace_id, id).await?);
    assert!(!revoke(&store, other_owner.id, other_workspace, id).await?);
    assert!(revoke(&store, owner.id, workspace_id, id).await?);
    assert!(!revoke(&store, owner.id, workspace_id, id).await?);
    assert_eq!(accept(&store, existing.id, token.as_secret().to_owned()).await?, None);

    let new_token = prepare_mailbox_invitation(
        &store,
        &OsInvitationTokens,
        owner.id,
        workspace_id,
        "revoked@example.test",
    )
    .await?
    .expect("valid invitation");
    let new_id = db::table("workspace_invitations")
        .filter(col("token_digest").eq(new_token.digest()))
        .value::<u64>("id")
        .await?
        .expect("invitation ID");
    assert!(revoke(&store, owner.id, workspace_id, new_id).await?);
    assert_eq!(
        enroll(
            &store,
            new_token.as_secret().to_owned(),
            "Revoked",
            NEW_ACCOUNT_PASSWORD
        )
        .await?,
        None
    );
    assert!(
        User::first_where(User::email.eq("revoked@example.test"))
            .await?
            .is_none()
    );
    Ok(())
}

#[laravel::test]
async fn enrollment_never_replaces_an_existing_account_and_rolls_back_on_insert_failure(
    app: Application,
) -> laravel::Result<()> {
    let owner = app::testing::legacy_owner().await?;
    let workspace_id = app::testing::legacy_project()
        .await?
        .workspace_id
        .expect("legacy workspace");
    let existing = User::factory()
        .unverified()
        .state(|user, _| user.email("Historical@Example.test"))
        .create()
        .await?;
    let store = LaravelInvitationStore;
    let old_token = prepare_mailbox_invitation(&store, &OsInvitationTokens, owner.id, workspace_id, &existing.email)
        .await?
        .expect("valid invitation");
    assert_eq!(
        enroll(
            &store,
            old_token.as_secret().to_owned(),
            "Replacement",
            NEW_ACCOUNT_PASSWORD
        )
        .await?,
        None
    );
    let historical = User::first_where(User::id.eq(existing.id))
        .await?
        .expect("existing user");
    assert_eq!(historical.password.as_str(), existing.password.as_str());
    assert!(historical.email_verified_at.is_none());

    let new_token = prepare_mailbox_invitation(
        &store,
        &OsInvitationTokens,
        owner.id,
        workspace_id,
        "rollback@example.test",
    )
    .await?
    .expect("valid invitation");
    let db = db::default_connection()?;
    let (enable, disable) = membership_insert_failure_sql(db.driver());
    db.query(enable).unprepared().await?;
    assert!(
        enroll(
            &store,
            new_token.as_secret().to_owned(),
            "Rollback",
            NEW_ACCOUNT_PASSWORD
        )
        .await
        .is_err()
    );
    app.assert_database_has(
        "workspace_invitations",
        json!({ "token_digest": new_token.digest(), "accepted_at": null }),
    )
    .await;
    assert!(
        User::first_where(User::email.eq("rollback@example.test"))
            .await?
            .is_none()
    );
    db.query(disable).unprepared().await?;
    assert_eq!(
        enroll(
            &store,
            new_token.as_secret().to_owned(),
            "Rollback",
            NEW_ACCOUNT_PASSWORD
        )
        .await?,
        Some(workspace_id),
    );
    Ok(())
}
