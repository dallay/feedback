use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("feedbacks", |table| {
            table.string("reproduction_path").length(512).nullable();
            table.string("reproduction_app_version").length(64).nullable();
            table.integer("reproduction_viewport_width").nullable();
            table.integer("reproduction_viewport_height").nullable();
        })
        .await
}
