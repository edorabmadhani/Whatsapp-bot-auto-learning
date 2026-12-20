use laravel::auth::social::{self, Provider};
use laravel::testing::prelude::*;

use laravel::model::update;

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
async fn email_tidak_terdaftar_ditolak_lewat_google(app: Application) {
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
async fn akun_yang_sudah_ada_bisa_masuk_lewat_google(app: Application) {
    let mut user = User::factory().create().await.unwrap();
    update!(user { email: "staf@usaha.id" }).await.unwrap();
    let _social = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("google-staf").verified_email("staf@usaha.id"),
    );

    let response = app.get("/auth/google/callback").await;
    response.assert_redirect_to("/");
    app.get("/api/auth/saya")
        .with_cookies_from(&response)
        .await
        .assert_ok()
        .assert_json_path("data.email", "staf@usaha.id");
}

#[laravel::test]
async fn akun_ditangguhkan_ditolak(app: Application) {
    let mut user = User::factory().create().await.unwrap();
    update!(user { email: "tangguh@contoh.id", status: "nonaktif" })
        .await
        .unwrap();
    let _social = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("google-tangguh").verified_email("tangguh@contoh.id"),
    );

    app.get("/auth/google/callback")
        .await
        .assert_redirect_to("/masuk?galat=akses");
    app.get("/api/auth/saya").acting_as(&user).await.assert_status(403);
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
async fn redirect_google_memakai_redirect_uri_dari_konfigurasi() {
    // Tanpa social::fake: redirect asli dibangun dari kredensial env.
    // GOOGLE_REDIRECT_URI lengkap (sesuai APP_URL https) harus dipakai apa
    // adanya, bukan dibangun dari skema request asal (http di balik tunnel).
    let app = app::testing::configure()
        .with_envs([
            ("APP_URL", "https://wabot.example.com"),
            ("GOOGLE_CLIENT_ID", "client-id-uji"),
            ("GOOGLE_CLIENT_SECRET", "client-secret-uji"),
            (
                "GOOGLE_REDIRECT_URI",
                "https://wabot.example.com/auth/google/callback",
            ),
        ])
        .create();

    let response = app.get("/api/auth/google").await;
    response.assert_redirect();
    response.assert_header_contains(
        "location",
        "redirect_uri=https%3A%2F%2Fwabot.example.com%2Fauth%2Fgoogle%2Fcallback",
    );
    let lokasi = response.header("location").unwrap_or_default();
    assert!(
        lokasi.starts_with("https://accounts.google.com/"),
        "lokasi tak terduga: {lokasi}"
    );
    assert!(
        !lokasi.contains("redirect_uri=http%3A"),
        "redirect_uri masih memakai skema http: {lokasi}"
    );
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

#[laravel::test]
async fn superadmin_kedua_dari_daftar_env_dapat_akses_penuh(app: Application) {
    let _social = social::fake().with(
        Provider::GOOGLE,
        social::User::fake("google-admin2").verified_email("admin2@contoh.id"),
    );

    let response = app.get("/auth/google/callback").await;
    response.assert_redirect_to("/");

    app.get("/api/auth/saya")
        .with_cookies_from(&response)
        .await
        .assert_ok()
        .assert_json_path("data.peran", "superadmin")
        .assert_json_path("data.peran_platform", "superadmin")
        .assert_json_path("data.superadmin_platform", true);
    app.get("/api/pengaturan")
        .with_cookies_from(&response)
        .await
        .assert_ok();
}

#[laravel::test]
async fn masuk_dengan_sandi(app: Application) {
    let mut user = User::factory().create().await.unwrap();
    update!(user { email: "admin@usaha.id", password: "rahasia-panjang" }).await.unwrap();

    let response = app
        .post("/api/auth/masuk")
        .json(serde_json::json!({ "email": "Admin@Usaha.id", "password": "rahasia-panjang" }))
        .await;
    response.assert_ok().assert_json_path("data.email", "admin@usaha.id");

    app.get("/api/auth/saya")
        .with_cookies_from(&response)
        .await
        .assert_ok()
        .assert_json_path("data.peran", "superadmin")
        .assert_json_path("data.punya_sandi", true);
}

#[laravel::test]
async fn sandi_salah_ditolak(app: Application) {
    let mut user = User::factory().create().await.unwrap();
    update!(user { email: "admin@usaha.id", password: "rahasia-panjang" }).await.unwrap();

    app.post("/api/auth/masuk")
        .json(serde_json::json!({ "email": "admin@usaha.id", "password": "salah-sekali" }))
        .await
        .assert_status(422)
        .assert_json_path("success", false);
    app.get("/api/auth/saya").await.assert_status(401);
}

#[laravel::test]
async fn akun_nonaktif_tidak_bisa_masuk_dengan_sandi(app: Application) {
    let mut user = User::factory().create().await.unwrap();
    update!(user { email: "lama@usaha.id", password: "rahasia-panjang", status: "nonaktif" })
        .await
        .unwrap();

    app.post("/api/auth/masuk")
        .json(serde_json::json!({ "email": "lama@usaha.id", "password": "rahasia-panjang" }))
        .await
        .assert_status(403);
}

#[laravel::test]
async fn opsi_login_tanpa_google() {
    let app = app::testing::configure().with_env("GOOGLE_CLIENT_ID", "").create();
    app.get("/api/auth/opsi")
        .await
        .assert_ok()
        .assert_json_path("data.sandi", true)
        .assert_json_path("data.google", false);
}

#[laravel::test]
async fn opsi_login_dengan_google() {
    let app = app::testing::configure().with_env("GOOGLE_CLIENT_ID", "client-uji").create();
    app.get("/api/auth/opsi")
        .await
        .assert_ok()
        .assert_json_path("data.google", true);
}
