use std::future::Future;

use super::super::domain::annotation::AnnotationDraft;

pub(crate) trait FeedbackAnnotationStore: Sync {
    type Error;

    /// Resolve the target in its authorized project before validating and persisting the draft.
    fn apply(&self, draft: AnnotationDraft) -> impl Future<Output = Result<(), Self::Error>> + Send;
}

pub(crate) async fn add_private_note<S: FeedbackAnnotationStore>(store: &S, body: String) -> Result<(), S::Error> {
    store.apply(AnnotationDraft::PrivateNote(body)).await
}

pub(crate) async fn set_issue_link<S: FeedbackAnnotationStore>(
    store: &S,
    link: Option<String>,
) -> Result<(), S::Error> {
    store.apply(AnnotationDraft::IssueLink(link)).await
}
