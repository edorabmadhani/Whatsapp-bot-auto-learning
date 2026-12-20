use laravel::db::AnyTransaction;

/// `batas_persisten`: penghitung rate limit yang bertahan saat restart
/// (login, unggahan, permintaan AI).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("batas_persisten", |table| {
            table.id();
            table.string("kunci").unique();
            table.big_integer("jendela_mulai");
            table.integer("hitungan").default(0);
            table.big_integer("diperbarui_pada");
            table.timestamps();
        })
        .await?;
    Ok(())
}
