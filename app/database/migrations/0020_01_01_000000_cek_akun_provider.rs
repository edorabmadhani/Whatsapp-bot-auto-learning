use laravel::db::AnyTransaction;

/// F-OAUTH-2 (Audit #3): identitas akun hasil "Cek akun" + id_token
/// (terenkripsi, sumber klaim identitas ChatGPT) + cap waktu cek terakhir.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("provider_ai", |table| {
            table.string("akun_email").nullable();
            table.string("akun_nama").nullable();
            table.text("oauth_id_token").nullable();
            table.timestamp("terakhir_cek_pada").nullable();
        })
        .await
}
