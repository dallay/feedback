use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("projects", |table| {
            table.string("github_repository").length(200).nullable();
            table.string("linear_workspace").length(100).nullable();
            table.string("linear_team_key").length(32).nullable();
        })
        .await
}
