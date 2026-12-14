use super::domain::WorkspaceDraft;

pub(crate) enum Creation {
    Created,
    SlugTaken,
}

pub(crate) trait WorkspaceProvisioningStore {
    type Error;

    /// Persist both the empty workspace and its first owner or neither.
    async fn create_with_owner(&self, draft: &WorkspaceDraft<'_>, owner_id: u64) -> Result<Creation, Self::Error>;
}

pub(crate) const fn can_provision(configured_user_id: u64, current_user_id: u64) -> bool {
    configured_user_id != 0 && configured_user_id == current_user_id
}
