use laravel::db::AnyTransaction;

/// Isolasi tenant Fase 2.
///
/// - `log_autoreply.usaha_id` dan `serah_terima.usaha_id`: dulu hanya
///   terhubung lewat percakapan; kolom langsung memungkinkan saringan
///   tenant pada daftar berpaginasi. Backfill dari `percakapan`.
/// - `fungsi_ai.usaha_id`: pemetaan fungsi -> provider/model menjadi per
///   tenant. NULL = bawaan platform. Baris lama (satu pemilik) ditempel
///   ke usaha pertama, sama seperti provider_ai pada migrasi 0035, agar
///   provider BYOK pemilik tidak menjadi bawaan yang bisa dipakai tenant lain.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("log_autoreply", |table| {
            table.big_integer("usaha_id").nullable().index();
        })
        .await?;
    tx.schema()
        .alter("serah_terima", |table| {
            table.big_integer("usaha_id").nullable().index();
        })
        .await?;
    tx.schema()
        .alter("fungsi_ai", |table| {
            table.big_integer("usaha_id").nullable().index();
        })
        .await?;
    for sql in [
        "UPDATE log_autoreply SET usaha_id = \
         (SELECT p.usaha_id FROM percakapan p WHERE p.id = log_autoreply.percakapan_id) \
         WHERE usaha_id IS NULL",
        "UPDATE serah_terima SET usaha_id = \
         (SELECT p.usaha_id FROM percakapan p WHERE p.id = serah_terima.percakapan_id) \
         WHERE usaha_id IS NULL",
        "UPDATE fungsi_ai SET usaha_id = (SELECT MIN(id) FROM usaha) \
         WHERE usaha_id IS NULL AND EXISTS (SELECT 1 FROM usaha)",
    ] {
        tx.query(sql).statement().await?;
    }
    Ok(())
}
