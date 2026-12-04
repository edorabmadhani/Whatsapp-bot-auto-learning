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
    laravel::url::temporary_signed_route(
        app::http::handlers::tautan::buka,
        10.minutes(),
        baris.nonce.as_str(),
    )
    .unwrap()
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

    app.get("/api/auth/saya")
        .with_cookies_from(&response)
        .await
        .assert_ok();

    app.get(&potong).await.assert_status(403);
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
        .create();

    app.command("masuk:tautan")
        .await
        .assert_failed()
        .assert_error_output_contains("ULTIWA_SUPERADMIN_EMAIL");
}
