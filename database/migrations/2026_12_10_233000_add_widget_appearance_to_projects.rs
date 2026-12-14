use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("projects", |table| {
            table.string("button_label_en").length(40).nullable();
            table.string("button_label_es").length(40).nullable();
            table.string("button_background_color").length(7).nullable();
            table.string("button_text_color").length(7).nullable();
            table.string("button_radius").length(4).nullable();
            table.string("button_position").length(12).nullable();
            table.string("panel_background_color").length(7).nullable();
            table.string("panel_text_color").length(7).nullable();
            table.string("panel_accent_color").length(7).nullable();
            table.integer("panel_width").nullable();
        })
        .await
}
