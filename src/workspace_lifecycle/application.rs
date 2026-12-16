//! Workspace lifecycle use cases. A store serializes authorization and persistence.

use super::domain::Denial;

pub(crate) use super::domain::Command;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Updated,
    Left,
}

pub(crate) trait LifecycleStore {
    type Error;

    async fn execute(
        &self,
        user_id: u64,
        slug: &str,
        command: Command<'_>,
    ) -> Result<Result<Outcome, Denial>, Self::Error>;
}
