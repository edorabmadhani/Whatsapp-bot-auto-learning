use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("usaha", |table| {
            table.text("gaya_bahasa").nullable();
        })
        .await?;
    tx.schema()
        .alter("percakapan", |table| {
            table.timestamp("terakhir_dibalas_pada").nullable();
        })
        .await
}
