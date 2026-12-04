use laravel::testing::prelude::*;

use app::models::{Pengaturan, Usaha, User};

#[laravel::test]
async fn mode_satu_utama_otomatis(app: Application) {
    let user = User::factory().create().await.unwrap();
    app.get("/api/usaha")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.total", 1)
        .assert_json_path("data.items.0.nama", "Utama")
        .assert_json_path("data.items.0.slug", "utama");
    // Panggil lagi — tetap tepat satu.
    app.get("/api/usaha").acting_as(&user).await.assert_ok().assert_json_path("data.total", 1);
    assert_eq!(Usaha::query().count().await.unwrap(), 1);
}

#[laravel::test]
async fn mode_satu_tolak_tambah_dan_hapus(app: Application) {
    let user = User::factory().create().await.unwrap();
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
async fn mode_multi_crud_penuh(app: Application) {
    let user = User::factory().create().await.unwrap();
    Pengaturan::simpan("mode_usaha", "multi").await.unwrap();

    let r = app
        .post("/api/usaha")
        .acting_as(&user)
        .json(serde_json::json!({ "nama": "Cuci Mobil" }))
        .await;
    r.assert_created().assert_json_path("data.slug", "cuci-mobil");
    let id = Usaha::first_where(Usaha::slug.eq("cuci-mobil")).await.unwrap().unwrap().id;

    app.patch(&format!("/api/usaha/{id}"))
        .acting_as(&user)
        .json(serde_json::json!({ "nama": "Cuci Mobil Premium" }))
        .await
        .assert_ok()
        .assert_json_path("data.nama", "Cuci Mobil Premium");

    app.delete(&format!("/api/usaha/{id}")).acting_as(&user).await.assert_no_content();

    // Daftar hanya memuat yang aktif; yang dihapus tidak tampil.
    app.get("/api/usaha")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.total", 1); // hanya Utama (dibuat otomatis saat GET)
}

#[laravel::test]
async fn slug_bentrok_unik(app: Application) {
    let user = User::factory().create().await.unwrap();
    Pengaturan::simpan("mode_usaha", "multi").await.unwrap();
    app.post("/api/usaha").acting_as(&user).json(serde_json::json!({ "nama": "Cuci Mobil" })).await.assert_created();
    app.post("/api/usaha")
        .acting_as(&user)
        .json(serde_json::json!({ "nama": "Cuci Mobil" }))
        .await
        .assert_created()
        .assert_json_path("data.slug", "cuci-mobil-2");
}

#[laravel::test]
async fn butuh_login(app: Application) {
    app.get("/api/usaha").await.assert_status(401);
    app.post("/api/usaha").json(serde_json::json!({ "nama": "X" })).await.assert_status(401);
}
