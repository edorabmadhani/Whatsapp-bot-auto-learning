use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("pengaturan", |table| {
            table.string("kunci").primary();
            table.text("nilai");
        })
        .await
}
