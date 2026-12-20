use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("token_mcp", |table| {
            table.id();
            table.string("nama");
            table.string("hash").unique();
            table.string("cakupan");
            table.timestamp("terakhir_dipakai_pada").nullable();
            table.timestamp("dicabut_pada").nullable();
            table.timestamps();
        })
        .await
}
