use crate::projects::domain::origin::{ExactOrigin, InvalidOrigin};

#[derive(Debug, Eq, PartialEq)]
pub(crate) enum OriginWrite {
    Applied(u64),
    InvalidOrigin,
}

/// The write adapter is bound to the workspace from a verified owner membership.
pub(crate) trait ProjectOriginStore {
    type Error;

    async fn create(&self, name: &str, origin: ExactOrigin<'_>) -> Result<u64, Self::Error>;
    /// Resolve the scoped project before interpreting the validation result, to preserve not-found semantics.
    async fn allow(
        &self,
        project_id: u64,
        origin: Result<ExactOrigin<'_>, InvalidOrigin>,
    ) -> Result<OriginWrite, Self::Error>;
    async fn revoke(&self, project_id: u64, origin_id: u64) -> Result<u64, Self::Error>;
}

pub(crate) async fn create_project<S: ProjectOriginStore>(
    store: &S,
    name: &str,
    raw_origin: &str,
) -> Result<OriginWrite, S::Error> {
    let Ok(origin) = ExactOrigin::parse(raw_origin) else {
        return Ok(OriginWrite::InvalidOrigin);
    };
    store.create(name, origin).await.map(OriginWrite::Applied)
}

pub(crate) async fn allow_origin<S: ProjectOriginStore>(
    store: &S,
    project_id: u64,
    raw_origin: &str,
) -> Result<OriginWrite, S::Error> {
    store.allow(project_id, ExactOrigin::parse(raw_origin)).await
}

pub(crate) async fn revoke_origin<S: ProjectOriginStore>(
    store: &S,
    project_id: u64,
    origin_id: u64,
) -> Result<u64, S::Error> {
    store.revoke(project_id, origin_id).await
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Store;

    impl ProjectOriginStore for Store {
        type Error = &'static str;

        async fn create(&self, name: &str, origin: ExactOrigin<'_>) -> Result<u64, Self::Error> {
            assert_eq!((name, origin.as_str()), ("Example", "https://site.example"));
            Ok(42)
        }

        async fn allow(
            &self,
            project_id: u64,
            origin: Result<ExactOrigin<'_>, InvalidOrigin>,
        ) -> Result<OriginWrite, Self::Error> {
            match project_id {
                42 => Ok(origin.map_or(OriginWrite::InvalidOrigin, |_| OriginWrite::Applied(42))),
                _ => Err("not found"),
            }
        }

        async fn revoke(&self, project_id: u64, origin_id: u64) -> Result<u64, Self::Error> {
            assert_eq!((project_id, origin_id), (42, 7));
            Ok(project_id)
        }
    }

    #[tokio::test]
    async fn creation_only_passes_a_validated_origin_to_persistence() {
        assert_eq!(
            create_project(&Store, "Example", "invalid").await,
            Ok(OriginWrite::InvalidOrigin)
        );
        assert_eq!(
            create_project(&Store, "Example", "https://site.example").await,
            Ok(OriginWrite::Applied(42))
        );
    }

    #[tokio::test]
    async fn an_invalid_origin_does_not_override_project_lookup() {
        assert_eq!(allow_origin(&Store, 99, "invalid").await, Err("not found"));
        assert_eq!(
            allow_origin(&Store, 42, "invalid").await,
            Ok(OriginWrite::InvalidOrigin)
        );
        assert_eq!(
            allow_origin(&Store, 42, "https://site.example").await,
            Ok(OriginWrite::Applied(42))
        );
        assert_eq!(revoke_origin(&Store, 42, 7).await, Ok(42));
    }
}
