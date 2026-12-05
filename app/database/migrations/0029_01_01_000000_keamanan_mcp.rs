use laravel::db::AnyTransaction;

/// Pengetatan MCP hasil audit A2A Claude 2026-12-05:
/// - token_mcp.kedaluwarsa_pada: token statis baru diberi masa berlaku
///   (bawaan +90 hari, maks 90). Baris lama NULL = warisan tanpa
///   kedaluwarsa (tetap berlaku tahap ini; panel menandainya berisiko).
/// - token_mcp.terlindungi + oauth_klien.terlindungi: kredensial
///   terlindungi TIDAK bisa dicabut lewat MCP (panel saja).
/// - oauth_token.keluarga: id rumpun token sejak satu authorization
///   code; rotasi refresh mempertahankan keluarga yang sama, sehingga
///   pemakaian ulang refresh token lama bisa dideteksi dan seluruh
///   rumpun dicabut. Baris lama NULL (rumpun = klien-nya sendiri).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("token_mcp", |table| {
            table.timestamp("kedaluwarsa_pada").nullable();
            table.boolean("terlindungi").default(false);
        })
        .await?;
    tx.schema()
        .alter("oauth_klien", |table| {
            table.boolean("terlindungi").default(false);
        })
        .await?;
    tx.schema()
        .alter("oauth_token", |table| {
            table.string("keluarga").nullable();
        })
        .await
}
