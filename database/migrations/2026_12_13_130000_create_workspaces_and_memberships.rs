use laravel::db::{Transaction, col};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("workspaces", |table| {
            table.id();
            table.string("name").length(120);
            table.string("slug").length(80).unique();
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("workspace_memberships", |table| {
            table.id();
            table.foreign_id("workspace_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("role").length(16);
            table.timestamps();
            table.unique(["workspace_id", "user_id"]);
            table.index(["user_id", "workspace_id"]);
            table.check(
                "workspace_memberships_valid_role",
                col("role").is_in(["owner", "member"]),
            );
        })
        .await
}
