use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("fungsi_ai", |table| {
            table.id();
            table.string("fungsi").unique();
            table.foreign_id("provider_ai_id").nullable().references("provider_ai").null_on_delete();
            table.string("model").nullable();
            table.timestamp("dibuat_pada");
            table.timestamps();
        })
        .await
}
