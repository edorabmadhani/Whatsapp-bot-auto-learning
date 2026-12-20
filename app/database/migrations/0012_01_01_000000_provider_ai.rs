use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("provider_ai", |table| {
            table.id();
            table.string("nama");
            table.string("metode_auth").default("api_key");
            table.string("jenis_preset").nullable();
            table.string("base_url").nullable();
            table.text("api_key").nullable();
            table.text("oauth_access").nullable();
            table.text("oauth_refresh").nullable();
            table.text("oauth_verifier").nullable();
            table.string("oauth_state").nullable();
            table.timestamp("oauth_kedaluwarsa_pada").nullable();
            table.string("status_koneksi").default("belum");
            table.boolean("aktif").default(true);
            table.timestamp("dibuat_pada");
            table.timestamps();
        })
        .await
}
