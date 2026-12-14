use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    let users = tx.query("select id from users order by id limit 2").select().await?;
    let has_projects = tx
        .query("select id from projects limit 1")
        .select_one()
        .await?
        .is_some();
    if users.len() > 1 || (users.is_empty() && has_projects) {
        return Err(laravel::Error::new(
            500,
            std::io::Error::other(
                "Cannot infer the legacy Margindrop owner; resolve workspace ownership before migrating.",
            ),
        ));
    }

    tx.query("insert into workspaces (name, slug) values ('Default workspace', 'legacy')")
        .statement()
        .await?;

    if users.len() == 1 {
        tx.query(
            "insert into workspace_memberships (workspace_id, user_id, role) \
             select workspaces.id, users.id, 'owner' from workspaces cross join users where workspaces.slug = 'legacy'",
        )
        .statement()
        .await?;
    }

    tx.schema()
        .alter("projects", |table| {
            table.foreign_id("workspace_id").nullable().constrained();
            table.index(["workspace_id", "id"]);
        })
        .await?;

    tx.query(
        "update projects set workspace_id = (select id from workspaces where slug = 'legacy') where workspace_id is null",
    )
    .statement()
    .await?;

    Ok(())
}
