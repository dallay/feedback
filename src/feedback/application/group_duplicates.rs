use std::future::Future;

use super::super::domain::duplicate::{DuplicateAction, DuplicateEdit};

pub(crate) trait DuplicateStore: Sync {
    type Candidate;
    type Error;

    /// Apply a transition using the authorized project's locked, current report state.
    fn apply(&self, edit: DuplicateEdit) -> impl Future<Output = Result<(), Self::Error>> + Send;

    /// Find eligible duplicate candidates for the open report in the authorized project.
    fn candidates(
        &self,
        canonical_id: u64,
        query: Option<&str>,
    ) -> impl Future<Output = Result<Vec<Self::Candidate>, Self::Error>> + Send;
}

pub(crate) fn parse_candidate_id(query: &str) -> Option<u64> {
    query.strip_prefix('#').unwrap_or(query).parse::<u64>().ok()
}

pub(crate) async fn find_duplicate_candidates<S: DuplicateStore>(
    store: &S,
    canonical_id: u64,
    query: Option<&str>,
) -> Result<Vec<S::Candidate>, S::Error> {
    let normalized = query.map(str::trim).filter(|value| !value.is_empty());
    store.candidates(canonical_id, normalized).await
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

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    struct RecordingStore {
        queries: Mutex<Vec<(u64, Option<String>)>>,
    }

    impl DuplicateStore for RecordingStore {
        type Candidate = u64;
        type Error = ();

        async fn apply(&self, _edit: DuplicateEdit) -> Result<(), ()> {
            Ok(())
        }

        async fn candidates(&self, canonical_id: u64, query: Option<&str>) -> Result<Vec<u64>, ()> {
            self.queries
                .lock()
                .expect("lock queries")
                .push((canonical_id, query.map(str::to_owned)));
            Ok(vec![42])
        }
    }

    #[test]
    fn parses_exact_numeric_ids_with_or_without_leading_hash() {
        assert_eq!(parse_candidate_id("42"), Some(42));
        assert_eq!(parse_candidate_id("#42"), Some(42));
        assert_eq!(parse_candidate_id("#"), None);
        assert_eq!(parse_candidate_id("##42"), None);
        assert_eq!(parse_candidate_id("42 bug"), None);
        assert_eq!(parse_candidate_id("login"), None);
    }

    #[tokio::test]
    async fn trims_blank_and_padded_queries_before_calling_store() {
        let store = RecordingStore {
            queries: Mutex::new(Vec::new()),
        };

        assert_eq!(find_duplicate_candidates(&store, 7, Some("   ")).await, Ok(vec![42]));
        assert_eq!(
            find_duplicate_candidates(&store, 7, Some("  #19  ")).await,
            Ok(vec![42])
        );
        assert_eq!(find_duplicate_candidates(&store, 7, None).await, Ok(vec![42]));

        assert_eq!(
            *store.queries.lock().expect("lock queries"),
            vec![(7, None), (7, Some("#19".to_owned())), (7, None)]
        );
    }
}
