use laravel::console::{Console, command};
use laravel::db;
use laravel::model::create;

use crate::models::User;
use crate::services::workspaces::grant_legacy_owner;

#[command("owner:provision")]
pub async fn provision_owner(console: &mut Console) -> laravel::Result<u8> {
    if User::query().count().await? > 0 {
        console.error("An owner account already exists.");
        return Ok(1);
    }

    let name = console.ask("Owner name").required(true).await?;
    let email = console
        .ask("Owner email")
        .required(true)
        .validate(|email: &String| {
            if is_valid_email(email) {
                Ok(())
            } else {
                Err("Enter a valid email address.")
            }
        })
        .await?;
    let password = console
        .password("Owner password")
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
        .password("Confirm owner password")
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
        .confirm("Create the first owner account?")
        .default(false)
        .await?
    {
        return Ok(0);
    }

    db::transaction(async |_| {
        let user = create!(User {
            name: &name,
            email: email.to_ascii_lowercase(),
            password: &confirmation,
        })
        .await?;
        grant_legacy_owner(user.id).await
    })
    .await?;

    console.success("Owner account created.");

    Ok(0)
}

fn is_valid_email(value: &str) -> bool {
    let Some((local, domain)) = value.split_once('@') else {
        return false;
    };

    !local.is_empty()
        && local.len() <= 64
        && domain.len() <= 255
        && domain.contains('.')
        && !value.chars().any(char::is_whitespace)
        && domain.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
}

#[cfg(test)]
mod tests {
    use super::is_valid_email;

    #[test]
    fn owner_email_requires_a_qualified_domain() {
        assert!(is_valid_email("owner@example.com"));
        assert!(!is_valid_email("owner@localhost"));
    }
}
