use laravel::db::AnyTransaction;

/// Perbaikan audit SaaS (DeepSeek, 2026-12-09):
/// - rate limit persisten (tahan restart), notifikasi panel, invoice manual,
///   pengingat anti-duplikat, tiket bantuan.
/// - users.tos_versi, paket.harga_bulanan (NULL = hubungi admin),
///   usaha.wa_terverifikasi_pada (tenant lama dianggap terverifikasi),
///   undangan.jumlah_kirim + dikirim_ulang_pada.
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
    tx.schema()
        .create("notifikasi", |table| {
            table.id();
            table.big_integer("user_id").nullable().index();
            table.boolean("untuk_platform").default(false);
            table.string("jenis").index();
            table.string("judul");
            table.text("isi");
            table.big_integer("usaha_id").nullable().index();
            table.string("kunci_unik").nullable().unique();
            table.timestamp("dibaca_pada").nullable();
            table.timestamps();
        })
        .await?;
    tx.schema()
        .create("invoice", |table| {
            table.id();
            table.string("nomor").unique();
            table.foreign_id("usaha_id").references("usaha").cascade_on_delete();
            table.big_integer("paket_id").nullable();
            table.timestamp("periode_mulai");
            table.timestamp("periode_selesai");
            table.big_integer("jumlah").nullable();
            table.string("status").default("terbit");
            table.timestamp("dibayar_pada").nullable();
            table.string("catatan").nullable();
            table.timestamps();
        })
        .await?;
    tx.schema()
        .create("pengingat", |table| {
            table.id();
            table.big_integer("usaha_id").nullable().index();
            table.big_integer("user_id").nullable().index();
            table.string("jenis").index();
            table.string("kunci_unik").unique();
            table.text("pesan");
            table.timestamp("terkirim_pada").nullable();
            table.timestamps();
        })
        .await?;
    tx.schema()
        .create("tiket_bantuan", |table| {
            table.id();
            table.big_integer("user_id").nullable().index();
            table.string("nama");
            table.string("email").index();
            table.string("subjek");
            table.text("pesan");
            table.string("status").default("baru");
            table.timestamps();
        })
        .await?;
    tx.schema()
        .alter("users", |table| {
            table.string("tos_versi").nullable();
        })
        .await?;
    tx.schema()
        .alter("paket", |table| {
            table.big_integer("harga_bulanan").nullable();
        })
        .await?;
    tx.schema()
        .alter("usaha", |table| {
            table.timestamp("wa_terverifikasi_pada").nullable();
        })
        .await?;
    tx.schema()
        .alter("undangan", |table| {
            table.integer("jumlah_kirim").default(1);
            table.timestamp("dikirim_ulang_pada").nullable();
        })
        .await?;
    // Tenant lama tidak diganggu gerbang verifikasi WhatsApp.
    tx.query("UPDATE usaha SET wa_terverifikasi_pada = CURRENT_TIMESTAMP WHERE wa_terverifikasi_pada IS NULL")
        .statement()
        .await?;
    Ok(())
}
