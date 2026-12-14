use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("workspace_invitations", |table| {
            table.timestamp("revoked_at").nullable();
            table.boolean("mailbox_only").default(false);
        })
        .await
}
