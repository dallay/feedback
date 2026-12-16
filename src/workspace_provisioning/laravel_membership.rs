use laravel::db::{self, Builder, FromRow, col};

use super::membership::{Membership, MembershipReader};

pub(crate) struct LaravelMembershipReader;

#[derive(FromRow)]
struct Row {
    id: u64,
    role: String,
    personal_workspace_id: Option<u64>,
    slug: String,
    name: String,
}

impl From<Row> for Membership {
    fn from(row: Row) -> Self {
        Self {
            id: row.id,
            role: row.role,
            personal: row.personal_workspace_id.is_some(),
            slug: row.slug,
            name: row.name,
        }
    }
}

impl MembershipReader for LaravelMembershipReader {
    type Error = laravel::Error;

    async fn for_account(&self, user_id: u64, limit: Option<u64>) -> laravel::Result<Vec<Membership>> {
        let query = memberships(user_id);
        let query = match limit {
            Some(limit) => query.limit(limit),
            None => query,
        };
        Ok(query.get::<Row>().await?.into_iter().map(Membership::from).collect())
    }

    async fn by_slug(&self, user_id: u64, slug: &str) -> laravel::Result<Option<Membership>> {
        Ok(memberships(user_id)
            .filter(col("workspaces.slug").eq(slug))
            .first::<Row>()
            .await?
            .map(Membership::from))
    }
}

fn memberships(user_id: u64) -> Builder {
    db::table("workspace_memberships")
        .join(
            "workspaces",
            col("workspace_memberships.workspace_id").eq(col("workspaces.id")),
        )
        .left_join(
            "personal_workspaces",
            col("personal_workspaces.workspace_id").eq(col("workspaces.id")),
        )
        .select([
            col("workspaces.id").alias("id"),
            col("personal_workspaces.workspace_id").alias("personal_workspace_id"),
            col("workspace_memberships.role").alias("role"),
            col("workspaces.slug").alias("slug"),
            col("workspaces.name").alias("name"),
        ])
        .filter(col("workspace_memberships.user_id").eq(user_id))
        .filter(col("workspaces.archived_at").is_null())
        .order_by(col("workspaces.name").asc())
        .order_by(col("workspaces.slug").asc())
}
