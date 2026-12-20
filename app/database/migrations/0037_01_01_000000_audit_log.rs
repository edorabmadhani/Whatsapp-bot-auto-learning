use laravel::db::AnyTransaction;

/// - `audit_log`: jejak aksi sensitif (login, rahasia, nomor, kirim).
///   `metadata` hanya berisi data yang sudah disamarkan.
/// - `usaha.risiko_unofficial_disetujui_pada`: persetujuan risiko ban
///   jalur unofficial.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("audit_log", |table| {
            table.id();
            table.big_integer("aktor_user_id").nullable().index();
            table.string("aktor_email").nullable();
            table.big_integer("usaha_id").nullable().index();
            table.string("aksi").index();
            table.string("objek_jenis").nullable();
            table.big_integer("objek_id").nullable();
            table.text("metadata").nullable();
            table.string("ip").nullable();
            table.timestamp("waktu").index();
            table.timestamps();
        })
        .await?;
    tx.schema()
        .alter("usaha", |table| {
            table.timestamp("risiko_unofficial_disetujui_pada").nullable();
        })
        .await?;
    Ok(())
}
