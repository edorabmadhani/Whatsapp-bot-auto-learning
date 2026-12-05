use laravel::db::AnyTransaction;

/// Hasil deteksi model terakhir per provider — disimpan di server agar
/// daftar model tidak hilang setiap halaman Pengaturan AI dimuat ulang
/// (temuan pemilik 2026-12-05: "model yang sudah dideteksi tidak
/// tersimpan, jadi harus panggil model terus").
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("provider_ai", |table| {
            table.text("daftar_model").nullable();
            table.string("sumber_model").nullable();
            table.timestamp("model_dideteksi_pada").nullable();
        })
        .await
}
