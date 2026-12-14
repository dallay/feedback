use std::future::Future;

use super::super::domain::status::FeedbackStatus;

/// Persists a real transition, including its timeline and any delivery record.
pub(crate) trait FeedbackStatusStore: Sync {
    type Error;

    fn change(&self, desired: FeedbackStatus) -> impl Future<Output = Result<(), Self::Error>> + Send;
}

pub(crate) async fn change_status<S: FeedbackStatusStore>(store: &S, desired: FeedbackStatus) -> Result<(), S::Error> {
    store.change(desired).await
}
