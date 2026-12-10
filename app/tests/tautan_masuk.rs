use laravel::testing::prelude::*;
use laravel::time::ToSpan;

use app::models::TautanMasuk;

async fn tautan_terbaru() -> String {
    let baris = TautanMasuk::query()
        .latest(TautanMasuk::created_at)
        .first()
        .await
        .unwrap()
        .expect("tautan harus ada");
    laravel::url::temporary_signed_route(app::http::handlers::tautan::buka, 10.minutes(), baris.nonce.as_str()).unwrap()
}

#[laravel::test]
async fn tautan_sekali_pakai(app: Application) {
    app.command("masuk:tautan")
        .await
        .assert_successful()
        .assert_output_contains("/masuk/tautan/");

    let url = tautan_terbaru().await;
    let potong = url.split("localhost:8000").nth(1).unwrap().to_owned();

    let response = app.get(&potong).await;
    response.assert_redirect_to("/");

    app.get("/api/auth/saya").with_cookies_from(&response).await.assert_ok();

    app.get(&potong).await.assert_status(403);
}

/// Regresi Audit #3: live, tautan ditandatangani terhadap APP_URL https
/// publik, tetapi request tiba dari cloudflared di loopback sebagai http
/// dengan X-Forwarded-Proto/Host. Tanpa trust_proxies loopback, kernel
/// membuang header itu dan validasi tanda tangan selalu 403.
#[laravel::test]
async fn tautan_valid_lewat_proxy_loopback() {
    let app = app::testing::configure()
        .with_env("APP_URL", "https://chat.ozolab.id")
        .create();

    app.command("masuk:tautan").await.assert_successful();

    let url = app.scope(async || tautan_terbaru().await).await;
    assert!(url.starts_with("https://chat.ozolab.id/masuk/tautan/"), "url tak terduga: {url}");
    let potong = url.split("chat.ozolab.id").nth(1).unwrap().to_owned();

    // Request tiba di binary sebagai http lokal (origin-form seperti
    // server asli): tanpa header forward, tanda tangan https publik
    // memang harus ditolak.
    let lokal = format!("http://127.0.0.1:9010{potong}");
    app.get(&lokal).await.assert_status(403);

    // Dibuka sebagaimana cloudflared meneruskannya: X-Forwarded-* dari
    // proxy loopback tepercaya merekonstruksi origin publik https.
    // (403 di atas terjadi sebelum nonce ditandai dipakai.)
    let response = app
        .get(&lokal)
        .header("x-forwarded-proto", "https")
        .header("x-forwarded-host", "chat.ozolab.id")
        .await;
    response.assert_redirect_to("/");

    app.get("/api/auth/saya").with_cookies_from(&response).await.assert_ok();
}

#[laravel::test]
async fn tautan_kedaluwarsa(app: Application) {
    app.command("masuk:tautan").await.assert_successful();
    let url = tautan_terbaru().await;
    let potong = url.split("localhost:8000").nth(1).unwrap().to_owned();

    app.travel(11.minutes());

    app.get(&potong).await.assert_status(403);
}

#[laravel::test]
async fn tanpa_env_superadmin_gagal() {
    let app = app::testing::configure()
        .with_env("ULTIWA_SUPERADMIN_EMAIL", "")
        .with_env("ULTIWA_SUPERADMIN_EMAILS", "")
        .create();

    app.command("masuk:tautan")
        .await
        .assert_failed()
        .assert_error_output_contains("ULTIWA_SUPERADMIN_EMAIL");
}
