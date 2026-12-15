use std::future::Future;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Decision {
    Claim,
    Complete,
}

pub(crate) async fn invite<E, F: Future<Output = Result<(), E>>>(
    decide: impl Fn(Decision) -> F,
    enqueue: impl Future<Output = Result<(), E>>,
) -> Result<(), E> {
    // An invite cannot be enqueued until the inbox atomically binds its workspace.
    decide(Decision::Claim).await?;
    enqueue.await?;
    // If the last step fails, the same workspace can retry the existing invite.
    decide(Decision::Complete).await
}
