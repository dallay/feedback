use app::models::User;
use app::workspace_invitations::application::{accept, issue};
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
    let (enable, disable) = if db.driver() == db::Driver::Postgres {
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
    };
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
