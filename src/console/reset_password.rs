use laravel::console::{Console, command};
use laravel::db::{self, col};
use laravel::model::update;

use crate::models::User;

/// Operator recovery for self-hosted installations: there is no self-service
/// password reset yet, so a leaked or forgotten password previously meant
/// editing the database by hand. Resetting also revokes every stored session
/// for the account, so a hijacked session does not survive the rotation.
#[command("user:reset-password")]
pub async fn reset_password(console: &mut Console) -> laravel::Result<u8> {
    let email = console.ask("Account email").required(true).await?;
    let email = email.trim().to_ascii_lowercase();
    let Some(mut user) = User::first_where(User::email.eq(&email)).await? else {
        console.error("No account uses that email address.");
        return Ok(1);
    };

    let password = console
        .password("New password")
        .required(true)
        .validate(|password: &String| {
            if (12..=72).contains(&password.len()) {
                Ok(())
            } else {
                Err("Use a password between 12 and 72 bytes.")
            }
        })
        .await?;
    let confirmation = console
        .password("Confirm new password")
        .required(true)
        .validate(move |confirmation: &String| {
            if confirmation == &password {
                Ok(())
            } else {
                Err("The passwords do not match.")
            }
        })
        .await?;

    if !console
        .confirm("Reset this account's password and revoke all of its sessions?")
        .default(false)
        .await?
    {
        return Ok(0);
    }

    let password = laravel::hash::make(&confirmation).await?;
    let user_id = user.id;
    db::transaction(async move |_| {
        update!(user {
            password,
            remember_token: None,
        })
        .await?;
        // Database-backed sessions only; with another session driver this
        // table is unused and the delete is a no-op.
        db::table("sessions")
            .filter(col("user_id").eq(user_id))
            .delete()
            .await?;
        Ok::<_, laravel::Error>(())
    })
    .await?;

    console.success("Password reset and sessions revoked.");
    Ok(0)
}
