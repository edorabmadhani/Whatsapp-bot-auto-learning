use laravel::db::AnyTransaction;

/// Sakelar utama nomor: `aktif` terpisah dari `status` (koneksi).
/// Nomor yang baru tertaut/terdaftar mulai NONAKTIF (default false) —
/// terhubung tidak berarti langsung menerima & membalas chat; pemilik
/// menyalakannya sendiri dari panel. Chat masuk ke nomor nonaktif tetap
/// dicatat, hanya pipeline auto-reply yang tidak berjalan.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("nomor", |table| {
            table.boolean("aktif").default(false);
        })
        .await
}
