use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("workspace_invitations", |table| {
            table.id();
            table.foreign_id("workspace_id").constrained().cascade_on_delete();
            table.foreign_id("invited_by").references("users").cascade_on_delete();
            table.string("email").length(254);
            table.string("token_digest").length(64).unique();
            table.timestamp("expires_at");
            table.timestamp("accepted_at").nullable();
            table.timestamps();
            table.index(["workspace_id", "expires_at"]);
        })
        .await
}
