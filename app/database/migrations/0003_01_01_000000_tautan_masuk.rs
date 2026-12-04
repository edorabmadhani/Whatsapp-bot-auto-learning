use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("tautan_masuk", |table| {
            table.id();
            table.string("nonce").unique();
            table.timestamp("dipakai_pada").nullable();
            table.timestamp("kedaluwarsa_pada");
            table.timestamps();
        })
        .await
}
