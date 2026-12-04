use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("usaha", |table| {
            table.id();
            table.string("nama");
            table.string("slug").unique();
            table.boolean("aktif").default(true);
            table.timestamp("dibuat_pada");
            table.timestamps();
        })
        .await
}
