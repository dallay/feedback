use std::future::Future;

use super::super::domain::duplicate::{DuplicateAction, DuplicateCandidateSearch, DuplicateEdit};

pub(crate) trait DuplicateStore: Sync {
    type Candidate;
    type Error;

    /// Apply a transition using the authorized project's locked, current report state.
    fn apply(&self, edit: DuplicateEdit) -> impl Future<Output = Result<(), Self::Error>> + Send;

    /// Find eligible duplicate candidates in the same project for the open report.
    fn search_candidates(
        &self,
        canonical_id: u64,
        search: &DuplicateCandidateSearch,
    ) -> impl Future<Output = Result<Vec<Self::Candidate>, Self::Error>> + Send;
}

pub(crate) async fn search_duplicate_candidates<S: DuplicateStore>(
    store: &S,
    canonical_id: u64,
    raw_query: Option<&str>,
) -> Result<Vec<S::Candidate>, S::Error> {
    let search = DuplicateCandidateSearch::parse(raw_query);
    store.search_candidates(canonical_id, &search).await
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
