use laravel::db::AnyTransaction;

/// Jejak audit aksi provider AI (cek akun / refresh token), mengikuti pola
/// jejak_mcp: aktor, aksi, hasil, keterangan, waktu.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("jejak_provider", |table| {
            table.id();
            table.foreign_id("provider_ai_id").references("provider_ai").cascade_on_delete();
            table.string("nama_provider");
            table.string("aktor");
            table.string("aksi");
            table.string("hasil");
            table.text("keterangan").nullable();
            table.timestamp("waktu");
            table.timestamps();
        })
        .await
}
