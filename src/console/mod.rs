#[cfg(debug_assertions)]
mod ci_seed {
    use laravel::console::{Console, command};
    use laravel::db;
    use laravel::model::create;

    use crate::models::{Project, ProjectOrigin, User};
    use crate::services::workspaces::{grant_legacy_owner, legacy_workspace_id};

    #[command("ci:seed-invitation")]
    pub async fn seed_invitation_e2e(console: &mut Console) -> laravel::Result<u8> {
        use crate::workspace_invitations::{application, laravel_adapter};
        if std::env::var("APP_ENV").ok().as_deref() != Some("testing") {
            console.error("Set APP_ENV=testing to create synthetic browser-test data.");
            return Ok(1);
        }
        let owner = User::first_where(User::email.eq("ci-owner@example.com"))
            .await?
            .ok_or_else(|| laravel::abort(404))?;
        let token = application::prepare_mailbox_invitation(
            &laravel_adapter::LaravelInvitationStore,
            &laravel_adapter::OsInvitationTokens,
            owner.id,
            legacy_workspace_id().await?,
            "ci-invitee@example.com",
        )
        .await?
        .ok_or_else(|| laravel::abort(404))?;
        println!("{}", token.as_secret());
        Ok(0)
    }

    #[command("ci:seed-widget")]
    pub async fn seed_widget_e2e(console: &mut Console) -> laravel::Result<u8> {
        if std::env::var("APP_ENV").ok().as_deref() != Some("testing") {
            console.error("Set APP_ENV=testing to create synthetic browser-test data.");
            return Ok(1);
        }

        if User::query().count().await? > 0 {
            console.error("The browser-test database already has an owner.");
            return Ok(1);
        }

        let project_id = db::transaction(async |_| {
            let user = create!(User {
                name: "CI owner",
                email: "ci-owner@example.com",
                password: "ci-e2e-password",
            })
            .await?;
            grant_legacy_owner(user.id).await?;
            let workspace_id = legacy_workspace_id().await?;
            let project = create!(Project {
                name: "CI widget smoke test",
                workspace_id: Some(workspace_id),
            })
            .await?;
            create!(ProjectOrigin {
                project_id: project.id,
                workspace_id: Some(workspace_id),
                origin: "http://127.0.0.1:4173",
            })
            .await?;
            Ok(project.id)
        })
        .await?;

        println!("{project_id}");

        Ok(0)
    }
}
mod inspire;
mod provision_owner;
mod reset_password;

use laravel::schedule::{self, Schedule};

#[schedule::tasks]
fn schedule(schedule: &mut Schedule) {
    schedule.command("inspire").hourly();
    schedule.command("webhooks:recover").every_minute();
    schedule.command("workspaces:purge-expired").hourly();
    schedule.command("attachments:purge-expired").hourly();
}

#[laravel::console::command("webhooks:recover")]
pub async fn recover_webhooks() -> laravel::Result<()> {
    for delivery in crate::webhooks::laravel_adapter::pending_dispatches().await? {
        crate::jobs::SendWebhookDelivery::new(delivery.id, delivery.workspace_id)
            .dispatch_recoverably()
            .await;
    }
    Ok(())
}

/// Prompt for a new password and its confirmation, with the length rule both
/// operator commands share. Returns the confirmed password.
async fn prompt_new_password(
    console: &mut laravel::console::Console,
    label: &str,
    confirmation_label: &str,
) -> laravel::Result<String> {
    let password = console
        .password(label)
        .required(true)
        .validate(|password: &String| {
            if (12..=72).contains(&password.len()) {
                Ok(())
            } else {
                Err("Use a password between 12 and 72 bytes.")
            }
        })
        .await?;
    Ok(console
        .password(confirmation_label)
        .required(true)
        .validate(move |confirmation: &String| {
            if confirmation == &password {
                Ok(())
            } else {
                Err("The passwords do not match.")
            }
        })
        .await?)
}

#[laravel::console::command("workspaces:purge-expired")]
pub async fn purge_expired_workspaces(console: &mut laravel::console::Console) -> laravel::Result<()> {
    let count = crate::workspace_lifecycle::laravel_adapter::purge_expired().await?;
    console.info(format!("Purged {count} expired workspace(s)."));
    Ok(())
}

#[laravel::console::command("attachments:purge-expired")]
pub async fn purge_expired_attachments(console: &mut laravel::console::Console) -> laravel::Result<()> {
    let count = crate::feedback::application::attachments::purge_expired_attachments(
        &crate::feedback::infrastructure::laravel_feedback_attachments::LaravelAttachmentRetention,
    )
    .await?;
    console.info(format!("Purged {count} expired attachment(s)."));
    Ok(())
}
