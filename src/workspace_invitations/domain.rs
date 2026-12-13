use email_address::{EmailAddress, Options};
use sha2::{Digest, Sha256};

/// The only address allowed to redeem a workspace invitation.
pub struct InviteAddress(String);

impl InviteAddress {
    pub fn parse(address: &str) -> Option<Self> {
        // Match sign-in normalization. No provider-specific alias folding.
        let address = address.trim().to_lowercase();
        let options = Options::default()
            .without_display_text()
            .without_domain_literal()
            .with_required_tld();
        (address.len() <= 254 && EmailAddress::parse_with_options(&address, options).is_ok()).then_some(Self(address))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A bearer token deliberately not serializable or printable via Debug or Display.
pub struct InvitationToken(String);

impl InvitationToken {
    pub const LENGTH: usize = 64;

    pub fn parse(token: String) -> Option<Self> {
        (token.len() == Self::LENGTH
            && token
                .bytes()
                .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f')))
        .then_some(Self(token))
    }

    /// Hand off only to the delivery boundary. Do not persist the raw token.
    pub fn as_secret(&self) -> &str {
        &self.0
    }

    pub fn digest(&self) -> String {
        hex::encode(Sha256::digest(self.0.as_bytes()))
    }
}

/// Delivery status is independent of whether the recipient has used the invitation.
#[derive(Clone, Copy)]
pub(crate) enum DeliveryState {
    Queued,
    Sending,
    Sent,
    Failed,
    Unconfirmed,
}

impl DeliveryState {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Sending => "sending",
            Self::Sent => "sent",
            Self::Failed => "failed",
            Self::Unconfirmed => "unconfirmed",
        }
    }
}
