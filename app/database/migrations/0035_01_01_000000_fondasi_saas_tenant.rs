use laravel::db::AnyTransaction;

/// Fondasi SaaS Fase 1: `usaha` menjadi tenant.
///
/// - `paket` + seed Starter/Growth/Pro (limit awal, dapat diubah admin).
/// - `anggota_usaha`: membership user <-> tenant dengan peran
///   owner/admin/staf.
/// - `usaha.status_tenant/paket_id/trial_berakhir_pada/
///   langganan_berakhir_pada` dan `users.status/superadmin_platform`.
/// - `usaha_id` nullable pada provider_ai (NULL = provider platform
///   berkuota, terisi = BYOK tenant), koneksi_kirim (BYOK tenant), dan
///   token_mcp (+ `user_id` pembuat).
///
/// Backfill aman untuk database fresh (tidak ada user/usaha) maupun
/// database pribadi lama (1 user superadmin + usaha yang sudah ada):
/// user paling awal dianggap pemilik lama, dijadikan superadmin
/// platform dan owner semua usaha yang sudah ada; usaha lama menjadi
/// tenant `aktif` paket Pro; provider/Kirim/token lama ditempel ke
/// usaha pertama agar tidak berubah menjadi milik platform/tenant lain.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("paket", |table| {
            table.id();
            table.string("nama").unique();
            table.integer("limit_nomor").default(1);
            table.integer("limit_anggota").default(3);
            table.integer("limit_ai_per_bulan").default(1000);
            table.integer("limit_dokumen").default(20);
            table.integer("limit_grup").default(5);
            table.boolean("aktif").default(true);
            table.timestamps();
        })
        .await?;
    tx.schema()
        .create("anggota_usaha", |table| {
            table.id();
            table.foreign_id("usaha_id").references("usaha").cascade_on_delete();
            table.foreign_id("user_id").references("users").cascade_on_delete();
            table.string("peran").default("staf");
            table.string("status").default("aktif");
            table.timestamps();
            table.unique(["usaha_id", "user_id"]);
        })
        .await?;
    tx.schema()
        .alter("users", |table| {
            table.string("status").default("aktif");
            table.boolean("superadmin_platform").default(false);
        })
        .await?;
    tx.schema()
        .alter("usaha", |table| {
            table.string("status_tenant").default("trial");
            table.big_integer("paket_id").nullable().index();
            table.timestamp("trial_berakhir_pada").nullable();
            table.timestamp("langganan_berakhir_pada").nullable();
        })
        .await?;
    tx.schema()
        .alter("provider_ai", |table| {
            table.big_integer("usaha_id").nullable().index();
        })
        .await?;
    tx.schema()
        .alter("koneksi_kirim", |table| {
            table.big_integer("usaha_id").nullable().index();
        })
        .await?;
    tx.schema()
        .alter("token_mcp", |table| {
            table.big_integer("usaha_id").nullable().index();
            table.big_integer("user_id").nullable().index();
        })
        .await?;

    for sql in [
        "INSERT INTO paket (nama, limit_nomor, limit_anggota, limit_ai_per_bulan, \
         limit_dokumen, limit_grup, aktif, created_at, updated_at) \
         SELECT 'Starter', 1, 3, 1000, 20, 5, 1, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP \
         WHERE NOT EXISTS (SELECT 1 FROM paket WHERE nama = 'Starter')",
        "INSERT INTO paket (nama, limit_nomor, limit_anggota, limit_ai_per_bulan, \
         limit_dokumen, limit_grup, aktif, created_at, updated_at) \
         SELECT 'Growth', 3, 10, 5000, 100, 20, 1, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP \
         WHERE NOT EXISTS (SELECT 1 FROM paket WHERE nama = 'Growth')",
        "INSERT INTO paket (nama, limit_nomor, limit_anggota, limit_ai_per_bulan, \
         limit_dokumen, limit_grup, aktif, created_at, updated_at) \
         SELECT 'Pro', 10, 30, 20000, 500, 100, 1, CURRENT_TIMESTAMP, CURRENT_TIMESTAMP \
         WHERE NOT EXISTS (SELECT 1 FROM paket WHERE nama = 'Pro')",
    ] {
        tx.query(sql).statement().await?;
    }

    // Backfill database pribadi lama; semua pernyataan di bawah tidak
    // berpengaruh pada database fresh tanpa user/usaha.
    tx.query(
        "UPDATE users SET superadmin_platform = 1, status = 'aktif' \
         WHERE id = (SELECT MIN(id) FROM users)",
    )
    .statement()
    .await?;
    tx.query(
        "UPDATE usaha SET status_tenant = 'aktif', \
         paket_id = (SELECT id FROM paket WHERE nama = 'Pro')",
    )
    .statement()
    .await?;
    tx.query(
        "INSERT INTO anggota_usaha (usaha_id, user_id, peran, status, created_at, updated_at) \
         SELECT u.id, (SELECT MIN(id) FROM users), 'owner', 'aktif', \
         CURRENT_TIMESTAMP, CURRENT_TIMESTAMP FROM usaha u \
         WHERE EXISTS (SELECT 1 FROM users) \
         AND NOT EXISTS (SELECT 1 FROM anggota_usaha a \
                         WHERE a.usaha_id = u.id \
                         AND a.user_id = (SELECT MIN(id) FROM users))",
    )
    .statement()
    .await?;
    for sql in [
        "UPDATE provider_ai SET usaha_id = (SELECT MIN(id) FROM usaha) \
         WHERE usaha_id IS NULL AND EXISTS (SELECT 1 FROM usaha)",
        "UPDATE koneksi_kirim SET usaha_id = (SELECT MIN(id) FROM usaha) \
         WHERE usaha_id IS NULL AND EXISTS (SELECT 1 FROM usaha)",
        "UPDATE token_mcp SET usaha_id = (SELECT MIN(id) FROM usaha) \
         WHERE usaha_id IS NULL AND EXISTS (SELECT 1 FROM usaha)",
    ] {
        tx.query(sql).statement().await?;
    }
    tx.query(
        "UPDATE token_mcp SET user_id = (SELECT MIN(id) FROM users) \
         WHERE user_id IS NULL AND EXISTS (SELECT 1 FROM users)",
    )
    .statement()
    .await?;
    Ok(())
}
