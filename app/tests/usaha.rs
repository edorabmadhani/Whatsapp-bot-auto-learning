use laravel::model::update;
use laravel::testing::prelude::*;

use app::models::{Pengaturan, Usaha, User};

async fn superadmin() -> User {
    let mut user = User::factory().create().await.unwrap();
    update!(user { email: "pemilik@contoh.id" }).await.unwrap();
    user
}

#[laravel::test]
async fn mode_satu_utama_otomatis_untuk_superadmin(app: Application) {
    let user = superadmin().await;
    app.get("/api/usaha")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.total", 1)
        .assert_json_path("data.items.0.nama", "Utama")
        .assert_json_path("data.items.0.slug", "utama");
    app.get("/api/usaha").acting_as(&user).await.assert_ok().assert_json_path("data.total", 1);
    assert_eq!(Usaha::query().count().await.unwrap(), 1);
}

#[laravel::test]
async fn mode_satu_tolak_tambah_dan_hapus_untuk_superadmin(app: Application) {
    let user = superadmin().await;
    let utama = Usaha::utama().await.unwrap();
    app.post("/api/usaha")
        .acting_as(&user)
        .json(serde_json::json!({ "nama": "Kedua" }))
        .await
        .assert_status(422)
        .assert_json_path("success", false);
    app.delete(&format!("/api/usaha/{}", utama.id))
        .acting_as(&user)
        .await
        .assert_status(422);
    assert_eq!(Usaha::query().count().await.unwrap(), 1);
}

#[laravel::test]
async fn owner_bisa_tambah_usaha_dan_slug_unik(app: Application) {
    let user = User::factory().create().await.unwrap();
    Pengaturan::simpan("mode_usaha", "multi").await.unwrap();
    app.post("/api/usaha")
        .acting_as(&user)
        .json(serde_json::json!({ "nama": "Cuci Mobil" }))
        .await
        .assert_created()
        .assert_json_path("data.slug", "cuci-mobil");
    app.post("/api/usaha")
        .acting_as(&user)
        .json(serde_json::json!({ "nama": "Cuci Mobil" }))
        .await
        .assert_created()
        .assert_json_path("data.slug", "cuci-mobil-2");
    // Utama + dua usaha baru.
    app.get("/api/usaha").acting_as(&user).await.assert_ok().assert_json_path("data.total", 3);
}

#[laravel::test]
async fn butuh_login(app: Application) {
    app.get("/api/usaha").await.assert_status(401);
    app.post("/api/usaha").json(serde_json::json!({ "nama": "X" })).await.assert_status(401);
    app.post("/api/onboarding/usaha").json(serde_json::json!({ "nama": "X" })).await.assert_status(401);
}

#[laravel::test]
async fn hapus_usaha_permanen_di_mode_multi(app: Application) {
    let user = superadmin().await;
    Pengaturan::simpan("mode_usaha", "multi").await.unwrap();
    app.post("/api/usaha")
        .acting_as(&user)
        .json(serde_json::json!({ "nama": "Cabang" }))
        .await
        .assert_created();
    let cabang = Usaha::first_where(Usaha::slug.eq("cabang")).await.unwrap().unwrap();
    app.delete(&format!("/api/usaha/{}", cabang.id))
        .acting_as(&user)
        .await
        .assert_no_content();
    assert!(Usaha::find(cabang.id).await.unwrap().is_none());
}
