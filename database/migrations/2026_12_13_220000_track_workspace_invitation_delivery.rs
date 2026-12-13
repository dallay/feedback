use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("workspace_invitations", |table| {
            // NULL keeps existing invitations, including already delivered links, compatible.
            table.string("delivery_state").length(16).nullable();
        })
        .await
}
