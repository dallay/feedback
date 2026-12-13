use laravel::mail::{self, Message};
use url::Url;

use super::domain::{InvitationToken, InviteAddress};

/// Derive links only from operator-controlled application configuration.
pub(crate) fn invitation_url(base: &str, token: &InvitationToken) -> Option<Url> {
    let mut url = Url::parse(base).ok()?;
    if url.scheme() != "https" || url.host().is_none() || !url.username().is_empty() || url.password().is_some() {
        return None;
    }
    url.set_path("/invitations/accept");
    url.set_query(None);
    url.set_fragment(Some(token.as_secret()));
    Some(url)
}

/// Use the named provider only; the log/failover mailers must never handle bearer tokens.
pub(crate) async fn deliver(address: &InviteAddress, link: Url) -> bool {
    let send = mail::mailer("resend").to(address.as_str()).send(
        Message::new()
            .subject("Your Margindrop workspace invitation / Tu invitación a Margindrop")
            .text(format!(
                "Use this link within 24 hours to join your workspace.\n\n{link}\n\n                 Usa este enlace en las próximas 24 horas para unirte a tu espacio.\n\n                 If you weren't expecting this invitation, you can ignore this email.\n                 Si no esperabas esta invitación, puedes ignorar este correo."
            )),
    );
    matches!(
        tokio::time::timeout(std::time::Duration::from_secs(8), send).await,
        Ok(Ok(_))
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_use_the_configured_https_host_without_sending_the_token_in_get() {
        let token = InvitationToken::parse("a".repeat(InvitationToken::LENGTH)).unwrap();
        let link = invitation_url("https://margindrop.example/old?campaign=x", &token).unwrap();
        assert_eq!(link.host_str(), Some("margindrop.example"));
        assert_eq!(link.path(), "/invitations/accept");
        assert!(link.query().is_none());
        assert_eq!(link.fragment(), Some(token.as_secret()));
        assert!(invitation_url("http://insecure.example", &token).is_none());
        assert!(invitation_url("https://credentials@evil.example", &token).is_none());
    }
}
