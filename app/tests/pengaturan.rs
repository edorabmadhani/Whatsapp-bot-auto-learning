use laravel::testing::prelude::*;

use app::models::User;

#[laravel::test]
async fn bawaan(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    app.get("/api/pengaturan")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.mode_jalur", "campuran")
        .assert_json_path("data.mode_usaha", "satu")
        .assert_json_path("data.nomor_pemilik", serde_json::Value::Null);
}

#[laravel::test]
async fn ubah(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    app.patch("/api/pengaturan")
        .acting_as(&user)
        .json(serde_json::json!({ "mode_jalur": "cloud", "nomor_pemilik": "6281234567890" }))
        .await
        .assert_ok();

    app.get("/api/pengaturan")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.mode_jalur", "cloud")
        .assert_json_path("data.nomor_pemilik", "6281234567890");
}

#[laravel::test]
async fn nilai_salah_ditolak(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    app.patch("/api/pengaturan")
        .acting_as(&user)
        .json(serde_json::json!({ "mode_jalur": "sms" }))
        .await
        .assert_status(422)
        .assert_json_path("success", false);

    app.patch("/api/pengaturan")
        .acting_as(&user)
        .json(serde_json::json!({ "nomor_pemilik": "0812abc" }))
        .await
        .assert_status(422)
        .assert_json_path("success", false);
}

#[laravel::test]
async fn butuh_login(app: Application) {
    app.get("/api/pengaturan").await.assert_status(401);
    app.patch("/api/pengaturan")
        .json(serde_json::json!({ "mode_jalur": "cloud" }))
        .await
        .assert_status(401);
}
