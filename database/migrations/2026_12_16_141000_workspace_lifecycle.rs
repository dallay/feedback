use laravel::db::Transaction;

/// NULL denotes an active workspace. Backfills and deploys never archive existing data.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("workspaces", |table| {
            table.big_integer("archived_at").nullable();
            table.foreign_id("archived_by").nullable().references("users").null_on_delete();
            table.index(["archived_at", "id"]);
            table.index(["archived_by", "archived_at"]);
        })
        .await
}
