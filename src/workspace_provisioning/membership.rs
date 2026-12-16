use serde::Serialize;

use super::domain::valid_slug;

#[derive(Debug, Serialize)]
pub(crate) struct Membership {
    #[serde(skip)]
    pub(crate) id: u64,
    #[serde(skip)]
    pub(crate) role: String,
    #[serde(skip)]
    pub(crate) personal: bool,
    pub(crate) slug: String,
    pub(crate) name: String,
}

impl Membership {
    pub(crate) fn is_owner(&self) -> bool {
        self.role == "owner"
    }
}

pub(crate) trait MembershipReader {
    type Error;

    async fn for_account(&self, user_id: u64, limit: Option<u64>) -> Result<Vec<Membership>, Self::Error>;
    async fn by_slug(&self, user_id: u64, slug: &str) -> Result<Option<Membership>, Self::Error>;
}

pub(crate) async fn visible<R: MembershipReader>(reader: &R, user_id: u64) -> Result<Vec<Membership>, R::Error> {
    let mut memberships = reader.for_account(user_id, None).await?;
    memberships.retain(|membership| valid_slug(&membership.slug));
    Ok(memberships)
}

pub(crate) async fn multiple<R: MembershipReader>(reader: &R, user_id: u64) -> Result<bool, R::Error> {
    Ok(reader.for_account(user_id, Some(2)).await?.len() > 1)
}

pub(crate) async fn select<R: MembershipReader>(
    reader: &R,
    user_id: u64,
    slug: Option<&str>,
) -> Result<Option<Membership>, R::Error> {
    if let Some(slug) = slug {
        return if valid_slug(slug) {
            reader.by_slug(user_id, slug).await
        } else {
            Ok(None)
        };
    }

    let mut memberships = reader.for_account(user_id, Some(2)).await?.into_iter();
    Ok(match (memberships.next(), memberships.next()) {
        (Some(workspace), None) => Some(workspace),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Reader(usize);

    impl MembershipReader for Reader {
        type Error = ();

        async fn for_account(&self, user_id: u64, limit: Option<u64>) -> Result<Vec<Membership>, ()> {
            assert_eq!(user_id, 7);
            assert_eq!(limit, Some(2));
            Ok((0..self.0).map(|id| workspace(id as u64)).collect())
        }

        async fn by_slug(&self, user_id: u64, slug: &str) -> Result<Option<Membership>, ()> {
            assert_eq!(user_id, 7);
            assert_eq!(slug, "north");
            Ok(Some(workspace(99)))
        }
    }

    fn workspace(id: u64) -> Membership {
        Membership {
            id,
            role: "owner".into(),
            personal: false,
            slug: "north".into(),
            name: "North".into(),
        }
    }

    #[tokio::test]
    async fn explicit_slug_uses_membership_lookup_and_rejects_malformed_values() {
        assert!(select(&Reader(2), 7, Some("bad slug")).await.unwrap().is_none());
        assert_eq!(select(&Reader(2), 7, Some("north")).await.unwrap().unwrap().id, 99);
    }

    #[tokio::test]
    async fn legacy_route_resolves_only_one_membership() {
        assert!(select(&Reader(0), 7, None).await.unwrap().is_none());
        assert!(select(&Reader(1), 7, None).await.unwrap().is_some());
        assert!(select(&Reader(2), 7, None).await.unwrap().is_none());
        assert!(multiple(&Reader(2), 7).await.unwrap());
    }
}
