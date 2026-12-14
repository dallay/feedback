use std::future::Future;

use super::super::domain::duplicate::{DuplicateAction, DuplicateEdit};

pub(crate) trait DuplicateStore: Sync {
    type Error;

    /// Apply a transition using the authorized project's locked, current report state.
    fn apply(&self, edit: DuplicateEdit) -> impl Future<Output = Result<(), Self::Error>> + Send;
}

pub(crate) async fn group_duplicate<S: DuplicateStore>(
    store: &S,
    canonical_id: u64,
    related_id: u64,
) -> Result<(), S::Error> {
    store
        .apply(DuplicateEdit {
            canonical_id,
            related_id,
            action: DuplicateAction::Group,
        })
        .await
}

pub(crate) async fn ungroup_duplicate<S: DuplicateStore>(
    store: &S,
    canonical_id: u64,
    related_id: u64,
) -> Result<(), S::Error> {
    store
        .apply(DuplicateEdit {
            canonical_id,
            related_id,
            action: DuplicateAction::Ungroup,
        })
        .await
}
