use std::future::Future;

const DEFAULT_CANDIDATE_LIMIT: u64 = 15;
const MAX_QUERY_CHARS: usize = 200;

pub(crate) trait DuplicateCandidateReader: Sync {
    type Candidate;
    type Error;

    fn search(
        &self,
        canonical_id: u64,
        query: Option<&str>,
        limit: u64,
    ) -> impl Future<Output = Result<Vec<Self::Candidate>, Self::Error>> + Send;
}

pub(crate) fn normalize_candidate_query(raw: Option<&str>) -> Option<&str> {
    let trimmed = raw.map(str::trim).filter(|query| !query.is_empty())?;
    let end = trimmed
        .char_indices()
        .nth(MAX_QUERY_CHARS)
        .map_or(trimmed.len(), |(index, _)| index);
    Some(&trimmed[..end])
}

pub(crate) async fn search_duplicate_candidates<R: DuplicateCandidateReader>(
    reader: &R,
    canonical_id: u64,
    raw_query: Option<&str>,
) -> Result<Vec<R::Candidate>, R::Error> {
    let query = normalize_candidate_query(raw_query);
    reader.search(canonical_id, query, DEFAULT_CANDIDATE_LIMIT).await
}

#[cfg(test)]
mod tests {
    use super::*;

    struct StubReader<'a> {
        expected_canonical_id: u64,
        expected_query: Option<&'a str>,
        expected_limit: u64,
    }

    impl DuplicateCandidateReader for StubReader<'_> {
        type Candidate = u64;
        type Error = &'static str;

        async fn search(&self, canonical_id: u64, query: Option<&str>, limit: u64) -> Result<Vec<u64>, &'static str> {
            assert_eq!(canonical_id, self.expected_canonical_id);
            assert_eq!(query, self.expected_query);
            assert_eq!(limit, self.expected_limit);
            Ok(vec![42])
        }
    }

    #[tokio::test]
    async fn trims_query_and_applies_default_limit() {
        let reader = StubReader {
            expected_canonical_id: 10,
            expected_query: Some("checkout"),
            expected_limit: DEFAULT_CANDIDATE_LIMIT,
        };
        let results = search_duplicate_candidates(&reader, 10, Some("  checkout  "))
            .await
            .unwrap();
        assert_eq!(results, vec![42]);
    }

    #[test]
    fn normalizes_blank_and_oversized_queries() {
        assert_eq!(normalize_candidate_query(None), None);
        assert_eq!(normalize_candidate_query(Some("   \t\n  ")), None);

        let long = "é".repeat(250);
        let normalized = normalize_candidate_query(Some(&long)).unwrap();
        assert_eq!(normalized.chars().count(), MAX_QUERY_CHARS);
    }
}
