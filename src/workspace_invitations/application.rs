use super::domain::{InvitationToken, InviteAddress};

/// Both operations are atomic. Persistence rechecks authority against the current data.
pub trait InvitationStore {
    type Error;

    fn issue(
        &self,
        owner_id: u64,
        workspace_id: u64,
        email: &InviteAddress,
        token_digest: &str,
    ) -> impl Future<Output = Result<bool, Self::Error>> + Send;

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
    let Some(email) = InviteAddress::parse(email) else {
        return Ok(None);
    };
    let token = tokens.new_token()?;
    let inserted = store.issue(owner_id, workspace_id, &email, &token.digest()).await?;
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
