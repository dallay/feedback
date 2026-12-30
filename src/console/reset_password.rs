use laravel::config::session::Driver;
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

    let confirmation = super::prompt_new_password(console, "New password", "Confirm new password").await?;

    // Follow the framework's session configuration instead of assuming the
    // default table on the default connection: SESSION_TABLE and
    // SESSION_CONNECTION may point elsewhere, and with a non-database driver
    // there is no session table to clear at all.
    let session = laravel::config().session.clone();
    let revokes_sessions =
        session_table_to_clear(&session.driver, &session.table, session.connection.as_deref()).is_some();
    let question = if revokes_sessions {
        "Reset this account's password and revoke all of its sessions?"
    } else {
        "Reset this account's password? Existing authentication is invalidated, but stored session data is not deleted with the current SESSION_DRIVER."
    };
    if !console.confirm(question).default(false).await? {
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
        if let Some((table, connection)) =
            session_table_to_clear(&session.driver, &session.table, session.connection.as_deref())
        {
            // A failure here propagates and rolls the password change back
            // (when the session table shares the default connection), rather
            // than reporting a revocation that did not happen.
            let sessions = db::table(table.to_owned()).filter(col("user_id").eq(user_id));
            let sessions = match connection {
                Some(connection) => sessions.connection(connection.to_owned()),
                None => sessions,
            };
            sessions.delete().await?;
        }
        Ok::<_, laravel::Error>(())
    })
    .await?;

    if revokes_sessions {
        console.success("Password reset and sessions revoked.");
    } else {
        console.warn(
            "Password reset. Existing authentication is invalidated by the password change, \
             but stored session data was not deleted: SESSION_DRIVER is not \"database\", \
             so there is no session table to clear. It remains until it expires.",
        );
    }
    Ok(0)
}

/// The session table and connection to clear for a driver, if it stores
/// sessions in a database table at all.
fn session_table_to_clear<'a>(
    driver: &Driver,
    table: &'a str,
    connection: Option<&'a str>,
) -> Option<(&'a str, Option<&'a str>)> {
    match driver {
        Driver::Database => Some((table, connection)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn database_driver_clears_the_configured_table_and_connection() {
        assert_eq!(
            session_table_to_clear(&Driver::Database, "app.sessions", Some("sessions")),
            Some(("app.sessions", Some("sessions")))
        );
        assert_eq!(
            session_table_to_clear(&Driver::Database, "sessions", None),
            Some(("sessions", None))
        );
    }

    #[test]
    fn other_drivers_require_no_session_table() {
        for driver in [
            Driver::File,
            Driver::Redis,
            Driver::Cookie,
            Driver::Memory,
            Driver::Custom("dynamodb".to_owned()),
        ] {
            assert_eq!(session_table_to_clear(&driver, "sessions", None), None);
        }
    }
}
