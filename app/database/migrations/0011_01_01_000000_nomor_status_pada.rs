use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("nomor", |table| {
            table.timestamp("status_pada").nullable();
        })
        .await
}
