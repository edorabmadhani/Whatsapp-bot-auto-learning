use laravel::db::AnyTransaction;

/// Log error terpusat (permintaan pemilik 2026-12-05): satu tempat untuk
/// semua kegagalan backend — API 5xx, job gagal, panggilan AI gagal,
/// error tool MCP, kegagalan kirim WhatsApp — lengkap dengan konteks
/// (rahasia tersamar), status dibaca, dan retensi 30 hari / 10.000 baris
/// (dipangkas perintah terjadwal `log:pangkas`).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("log_error", |table| {
            table.id();
            table.timestamp("dibuat_pada").index();
            table.string("level").index();
            table.string("sumber").index();
            table.text("pesan");
            table.text("konteks").nullable();
            table.foreign_id("usaha_id").nullable().references("usaha").null_on_delete();
            table.foreign_id("nomor_id").nullable().references("nomor").null_on_delete();
            table.boolean("sudah_dibaca").default(false);
            table.timestamps();
        })
        .await
}
