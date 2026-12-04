use laravel::auth::social::{self, Provider};
use laravel::testing::prelude::*;

use app::models::User;

#[laravel::test]
async fn superadmin_bisa_masuk(app: Application) {
    let _social = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("google-1")
            .name("Pemilik")
            .verified_email("pemilik@contoh.id"),
    );

    let awal = app.get("/api/auth/google?redirect=/pengaturan").await;
    awal.assert_redirect();

    let response = app
        .get("/auth/google/callback")
        .with_cookies_from(&awal)
        .await;
    response.assert_redirect_to("/pengaturan");

    app.get("/api/auth/saya")
        .with_cookies_from(&response)
        .await
        .assert_ok()
        .assert_json_path("data.email", "pemilik@contoh.id")
        .assert_json_path("data.peran", "superadmin");
}

#[laravel::test]
async fn email_lain_ditolak(app: Application) {
    let _social = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("google-2").verified_email("orang@lain.id"),
    );

    app.get("/auth/google/callback")
        .await
        .assert_redirect_to("/masuk?galat=akses");

    assert_eq!(User::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn email_belum_terverifikasi_ditolak(app: Application) {
    let _social = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("google-3").unverified_email("pemilik@contoh.id"),
    );

    app.get("/auth/google/callback")
        .await
        .assert_redirect_to("/masuk?galat=akses");

    assert_eq!(User::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn saya_tanpa_login_401(app: Application) {
    app.get("/api/auth/saya")
        .await
        .assert_status(401)
        .assert_json_path("success", false);
}

#[laravel::test]
async fn redirect_luar_diabaikan(app: Application) {
    let _social = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("google-4").verified_email("pemilik@contoh.id"),
    );

    let awal = app.get("/api/auth/google?redirect=https://jahat.id").await;
    awal.assert_redirect();

    app.get("/auth/google/callback")
        .with_cookies_from(&awal)
        .await
        .assert_redirect_to("/");
}

#[laravel::test]
async fn keluar_menghapus_sesi(app: Application) {
    let user = User::factory().create().await.unwrap();

    app.post("/api/auth/keluar")
        .acting_as(&user)
        .await
        .assert_no_content();

    app.get("/api/auth/saya").await.assert_status(401);
}
