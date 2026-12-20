use laravel::db::AnyTransaction;

/// Audit #3 F-TPL-1: indeks unik (usaha_id, nama, bahasa) pada
/// template_pesan menghitung juga baris nonaktif, sehingga nama template
/// yang sudah dihapus (soft-delete) tidak pernah bisa dipakai ulang —
/// handler membalas 422/500 selamanya. Ubah menjadi indeks unik PARSIAL
/// yang hanya berlaku untuk baris aktif (SQLite mendukung indeks parsial;
/// WaBotLearning hanya memakai SQLite per PRD §7).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("template_pesan", |table| {
            table.drop_unique("template_pesan_usaha_id_nama_bahasa_unique");
        })
        .await?;
    tx.query(
        "CREATE UNIQUE INDEX template_pesan_usaha_id_nama_bahasa_unique \
         ON template_pesan (usaha_id, nama, bahasa) WHERE aktif = 1",
    )
    .statement()
    .await?;
    Ok(())
}
