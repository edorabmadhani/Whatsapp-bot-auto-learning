use laravel::db::AnyTransaction;

/// SaaS Fase 3/4/6:
/// - `audit_log`: jejak aksi sensitif (login, peran, rahasia, nomor, paket,
///   kirim). `metadata` hanya berisi data yang sudah disamarkan.
/// - `pemakaian_bulanan`: hitung pemakaian per tenant per periode (YYYY-MM).
/// - `undangan`: undangan anggota/aktivasi beta; hanya hash token disimpan.
/// - `users.tos_disetujui_pada` dan `usaha.risiko_unofficial_disetujui_pada`:
///   persetujuan syarat layanan dan risiko ban jalur unofficial.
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
        .create("pemakaian_bulanan", |table| {
            table.id();
            table.foreign_id("usaha_id").references("usaha").cascade_on_delete();
            table.string("periode");
            table.integer("pesan_masuk").default(0);
            table.integer("pesan_keluar").default(0);
            table.integer("panggilan_ai").default(0);
            table.big_integer("token_ai").default(0);
            table.timestamps();
            table.unique(["usaha_id", "periode"]);
        })
        .await?;
    tx.schema()
        .create("undangan", |table| {
            table.id();
            table.foreign_id("usaha_id").references("usaha").cascade_on_delete();
            table.string("email").index();
            table.string("peran").default("staf");
            table.string("token_hash").unique();
            table.timestamp("kedaluwarsa_pada");
            table.timestamp("dipakai_pada").nullable();
            table.big_integer("dibuat_oleh").nullable();
            table.timestamps();
        })
        .await?;
    tx.schema()
        .alter("users", |table| {
            table.timestamp("tos_disetujui_pada").nullable();
        })
        .await?;
    tx.schema()
        .alter("usaha", |table| {
            table.timestamp("risiko_unofficial_disetujui_pada").nullable();
        })
        .await?;
    // Pemilik lama dianggap sudah menyetujui (akun sendiri).
    tx.query("UPDATE users SET tos_disetujui_pada = CURRENT_TIMESTAMP WHERE superadmin_platform = 1")
        .statement()
        .await?;
    Ok(())
}
