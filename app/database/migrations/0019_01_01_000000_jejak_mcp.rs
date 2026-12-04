use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("jejak_mcp", |table| {
            table.id();
            table.foreign_id("token_mcp_id").references("token_mcp").cascade_on_delete();
            table.string("nama_token");
            table.string("tool");
            table.text("argumen").nullable();
            table.string("hasil");
            table.timestamp("waktu");
            table.timestamps();
        })
        .await
}
