use laravel::db::AnyTransaction;

/// Kepemilikan per usaha: `usaha_id` nullable pada provider_ai,
/// koneksi_kirim, dan token_mcp (NULL = berlaku untuk semua usaha),
/// `user_id` pembuat token MCP, dan status akun pengguna
/// (`aktif`/`nonaktif`).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.string("status").default("aktif");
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
    Ok(())
}
