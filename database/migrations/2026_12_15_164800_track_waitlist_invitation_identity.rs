use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("workspace_invitations", |table| {
            table.big_integer("beta_requested_at").nullable();
        })
        .await
}
