use super::domain::{InvitationToken, InviteAddress};

/// Only the trusted mail-delivery port may handle mailbox-only invitation tokens.
#[derive(Clone, Copy)]
pub enum InvitationDelivery {
    ExistingAccount,
    MailboxOnly,
}

/// Persistence rechecks authority and keeps mutations atomic.
pub trait InvitationStore {
    type Error;

    fn issue(
        &self,
        owner_id: u64,
        workspace_id: u64,
        email: &InviteAddress,
        token_digest: &str,
        delivery: InvitationDelivery,
    ) -> impl Future<Output = Result<bool, Self::Error>> + Send;

    fn revoke(
        &self,
        owner_id: u64,
        workspace_id: u64,
        invitation_id: u64,
    ) -> impl Future<Output = Result<bool, Self::Error>> + Send;

    fn enroll(
        &self,
        mailbox_token_digest: &str,
        name: &str,
        password: &str,
    ) -> impl Future<Output = Result<Option<u64>, Self::Error>> + Send;

    fn accept(
        &self,
        signed_in_user_id: u64,
        token_digest: &str,
    ) -> impl Future<Output = Result<Option<u64>, Self::Error>> + Send;
}

pub trait InvitationTokenSource {
    type Error;

    fn new_token(&self) -> Result<InvitationToken, Self::Error>;
}

/// Issue a member invitation. Return its delivery token only after the record commits.
pub async fn issue<S: InvitationStore>(
    store: &S,
    tokens: &impl InvitationTokenSource<Error = S::Error>,
    owner_id: u64,
    workspace_id: u64,
    email: &str,
) -> Result<Option<InvitationToken>, S::Error> {
    issue_with_delivery(
        store,
        tokens,
        owner_id,
        workspace_id,
        email,
        InvitationDelivery::ExistingAccount,
    )
    .await
}

/// Return a token only to the server-side mail delivery boundary. Do not copy it to the owner.
pub async fn prepare_mailbox_invitation<S: InvitationStore>(
    store: &S,
    tokens: &impl InvitationTokenSource<Error = S::Error>,
    owner_id: u64,
    workspace_id: u64,
    email: &str,
) -> Result<Option<InvitationToken>, S::Error> {
    issue_with_delivery(
        store,
        tokens,
        owner_id,
        workspace_id,
        email,
        InvitationDelivery::MailboxOnly,
    )
    .await
}

async fn issue_with_delivery<S: InvitationStore>(
    store: &S,
    tokens: &impl InvitationTokenSource<Error = S::Error>,
    owner_id: u64,
    workspace_id: u64,
    email: &str,
    delivery: InvitationDelivery,
) -> Result<Option<InvitationToken>, S::Error> {
    let Some(email) = InviteAddress::parse(email) else {
        return Ok(None);
    };
    let token = tokens.new_token()?;
    let inserted = store
        .issue(owner_id, workspace_id, &email, &token.digest(), delivery)
        .await?;
    Ok(inserted.then_some(token))
}

/// Accept for an existing, signed-in, verified identity. Authority never comes from a form.
pub async fn accept<S: InvitationStore>(
    store: &S,
    signed_in_user_id: u64,
    raw_token: String,
) -> Result<Option<u64>, S::Error> {
    let Some(token) = InvitationToken::parse(raw_token) else {
        return Ok(None);
    };
    store.accept(signed_in_user_id, &token.digest()).await
}

/// Revoke an unused invitation by ID without disclosing its token.
pub async fn revoke<S: InvitationStore>(
    store: &S,
    owner_id: u64,
    workspace_id: u64,
    invitation_id: u64,
) -> Result<bool, S::Error> {
    store.revoke(owner_id, workspace_id, invitation_id).await
}

/// Create a member using a bearer token delivered exclusively to the invited mailbox.
/// Never wire this use case to invitation tokens shown to an owner or logged by a transport.
/// An existing account must use the authenticated acceptance path instead.
pub async fn enroll<S: InvitationStore>(
    store: &S,
    mailbox_token: String,
    name: &str,
    password: &str,
) -> Result<Option<u64>, S::Error> {
    let name = name.trim();
    if name.is_empty() || name.len() > 120 || !(12..=72).contains(&password.len()) {
        return Ok(None);
    }
    let Some(token) = InvitationToken::parse(mailbox_token) else {
        return Ok(None);
    };
    store.enroll(&token.digest(), name, password).await
}
