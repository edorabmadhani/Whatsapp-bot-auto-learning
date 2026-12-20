use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    // Klien OAuth 2.1 yang mendaftar sendiri (RFC 7591) untuk server MCP.
    // Semua klien bersifat publik (tanpa client_secret) — keamanan bertumpu
    // pada PKCE S256 + redirect_uri yang cocok persis.
    tx.schema()
        .create("oauth_klien", |table| {
            table.id();
            table.string("client_id").unique();
            table.string("nama");
            // JSON array string: daftar redirect_uri yang sah.
            table.text("redirect_uris");
            table.string("cakupan");
            table.timestamp("dibuat_pada");
            table.timestamp("dicabut_pada").nullable();
            table.timestamps();
        })
        .await?;
    // Kode otorisasi: sekali pakai, TTL 10 menit, hanya hash yang disimpan.
    tx.schema()
        .create("oauth_kode", |table| {
            table.id();
            table.string("kode_hash").unique();
            table
                .foreign_id("klien_id")
                .references("oauth_klien")
                .cascade_on_delete();
            table.foreign_id("user_id").references("users").cascade_on_delete();
            table.string("redirect_uri");
            table.string("cakupan");
            table.string("code_challenge");
            table.timestamp("kedaluwarsa_pada");
            table.timestamp("dipakai_pada").nullable();
            table.timestamps();
        })
        .await?;
    // Token akses + refresh (berpasangan, refresh berotasi). Hanya hash
    // yang disimpan; pencabutan langsung berlaku karena setiap panggilan
    // MCP memeriksa baris ini.
    tx.schema()
        .create("oauth_token", |table| {
            table.id();
            table
                .foreign_id("klien_id")
                .references("oauth_klien")
                .cascade_on_delete();
            table.foreign_id("user_id").references("users").cascade_on_delete();
            table.string("akses_hash").unique();
            table.string("refresh_hash").unique().nullable();
            table.string("cakupan");
            table.timestamp("kedaluwarsa_pada");
            table.timestamp("terakhir_dipakai_pada").nullable();
            table.timestamp("dicabut_pada").nullable();
            table.timestamp("dibuat_pada");
            table.timestamps();
        })
        .await?;
    // jejak_mcp: token_mcp_id menjadi nullable + kolom oauth_token_id,
    // agar panggilan MCP lewat OAuth tercatat di jejak yang sama. SQLite
    // tidak bisa mengubah kolom, jadi tabel dibangun ulang.
    tx.query(
        "CREATE TABLE `jejak_mcp_baru` (`id` integer primary key autoincrement not null, \
         `token_mcp_id` integer null, `oauth_token_id` integer null, \
         `nama_token` varchar not null, `tool` varchar not null, `argumen` text null, \
         `hasil` varchar not null, `waktu` datetime not null, \
         `created_at` datetime null, `updated_at` datetime null, \
         constraint `jejak_mcp_token_mcp_id_foreign` foreign key (`token_mcp_id`) references `token_mcp` (`id`) on delete cascade, \
         constraint `jejak_mcp_oauth_token_id_foreign` foreign key (`oauth_token_id`) references `oauth_token` (`id`) on delete set null)",
    )
    .statement()
    .await?;
    tx.query(
        "INSERT INTO `jejak_mcp_baru` (`id`, `token_mcp_id`, `oauth_token_id`, `nama_token`, `tool`, `argumen`, `hasil`, `waktu`, `created_at`, `updated_at`) \
         SELECT `id`, `token_mcp_id`, NULL, `nama_token`, `tool`, `argumen`, `hasil`, `waktu`, `created_at`, `updated_at` FROM `jejak_mcp`",
    )
    .statement()
    .await?;
    tx.query("DROP TABLE `jejak_mcp`").statement().await?;
    tx.query("ALTER TABLE `jejak_mcp_baru` RENAME TO `jejak_mcp`")
        .statement()
        .await?;
    Ok(())
}
