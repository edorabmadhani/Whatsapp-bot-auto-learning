use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

use app::models::{Nomor, Pengaturan, Usaha, User};

fn profil() -> serde_json::Value {
    serde_json::json!({"success":true,"data":{"phone":{"display_phone_number":"+62 812-3456-7890"},"scopes":["messages:send"]}})
}

async fn buat_koneksi(app: &Application, user: &User) {
    let _http = client::fake().with("api.kirim.ozolab.id/v1/me", client::response().json(profil()));
    app.post("/api/kirim")
        .acting_as(user)
        .json(serde_json::json!({ "api_key": "kir_test_a1b2" }))
        .await
        .assert_created();
}

#[laravel::test]
async fn koneksi_menjadi_nomor_official(app: Application) {
    let user = User::factory().create().await.unwrap();
    buat_koneksi(&app, &user).await;
    app.get("/api/nomor")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.total", 1)
        .assert_json_path("data.items.0.nomor", "6281234567890")
        .assert_json_path("data.items.0.jalur", "official")
        .assert_json_path("data.items.0.usaha_id", serde_json::Value::Null)
        .assert_json_path("data.items.0.status", "terhubung");
}

#[laravel::test]
async fn tempel_ke_usaha(app: Application) {
    let user = User::factory().create().await.unwrap();
    Pengaturan::simpan("mode_usaha", "multi").await.unwrap();
    buat_koneksi(&app, &user).await;
    let usaha = {
        app.post("/api/usaha")
            .acting_as(&user)
            .json(serde_json::json!({"nama":"Cuci Mobil"}))
            .await
            .assert_created();
        Usaha::first_where(Usaha::slug.eq("cuci-mobil")).await.unwrap().unwrap()
    };
    // Selaraskan dulu lewat GET.
    app.get("/api/nomor").acting_as(&user).await.assert_ok();
    let n = Nomor::query().get().await.unwrap().into_iter().next().unwrap();
    app.patch(&format!("/api/nomor/{}", n.id))
        .acting_as(&user)
        .json(serde_json::json!({ "usaha_id": usaha.id }))
        .await
        .assert_ok()
        .assert_json_path("data.usaha_id", usaha.id)
        .assert_json_path("data.usaha_nama", "Cuci Mobil");
}

#[laravel::test]
async fn usaha_tidak_ada_422(app: Application) {
    let user = User::factory().create().await.unwrap();
    buat_koneksi(&app, &user).await;
    app.get("/api/nomor").acting_as(&user).await.assert_ok();
    let n = Nomor::query().get().await.unwrap().into_iter().next().unwrap();
    app.patch(&format!("/api/nomor/{}", n.id))
        .acting_as(&user)
        .json(serde_json::json!({ "usaha_id": 9999 }))
        .await
        .assert_status(422);
}

#[laravel::test]
async fn label_dan_sistem_lama(app: Application) {
    let user = User::factory().create().await.unwrap();
    buat_koneksi(&app, &user).await;
    app.get("/api/nomor").acting_as(&user).await.assert_ok();
    let n = Nomor::query().get().await.unwrap().into_iter().next().unwrap();
    app.patch(&format!("/api/nomor/{}", n.id))
        .acting_as(&user)
        .json(serde_json::json!({ "label": "CS Utama", "dipakai_sistem_lama": true }))
        .await
        .assert_ok()
        .assert_json_path("data.label", "CS Utama")
        .assert_json_path("data.dipakai_sistem_lama", true);
    // Auto-reply dilarang untuk nomor sistem lama.
    app.patch(&format!("/api/nomor/{}", n.id))
        .acting_as(&user)
        .json(serde_json::json!({ "auto_reply": true }))
        .await
        .assert_status(422);
}

#[laravel::test]
async fn nomor_baru_nonaktif_dan_sakelar_aktif(app: Application) {
    let user = User::factory().create().await.unwrap();
    buat_koneksi(&app, &user).await;
    // Nomor yang muncul dari koneksi mulai nonaktif; status koneksi dan
    // sakelar aktif terekspos sebagai dua field yang berbeda.
    app.get("/api/nomor")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.items.0.aktif", false)
        .assert_json_path("data.items.0.status_koneksi", "terhubung");
    let n = Nomor::query().get().await.unwrap().into_iter().next().unwrap();
    app.patch(&format!("/api/nomor/{}", n.id))
        .acting_as(&user)
        .json(serde_json::json!({ "aktif": true }))
        .await
        .assert_ok()
        .assert_json_path("data.aktif", true)
        .assert_json_path("data.status", "terhubung");
    app.patch(&format!("/api/nomor/{}", n.id))
        .acting_as(&user)
        .json(serde_json::json!({ "aktif": false }))
        .await
        .assert_ok()
        .assert_json_path("data.aktif", false);
    assert!(!Nomor::find(n.id).await.unwrap().unwrap().aktif);
}

#[laravel::test]
async fn hapus_koneksi_nomor_tetap(app: Application) {
    let user = User::factory().create().await.unwrap();
    buat_koneksi(&app, &user).await;
    app.get("/api/nomor").acting_as(&user).await.assert_ok();
    let kid = app::models::KoneksiKirim::query().get().await.unwrap()[0].id;
    app.delete(&format!("/api/kirim/{kid}"))
        .acting_as(&user)
        .await
        .assert_no_content();
    app.get("/api/nomor")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.total", 1)
        .assert_json_path("data.items.0.status", "terputus")
        .assert_json_path("data.items.0.koneksi_kirim_id", serde_json::Value::Null);
}

#[laravel::test]
async fn sinkron_kirim_tidak_merebut_baris_unofficial(app: Application) {
    // Registrasi ganda: nomor yang sama sudah tertaut unofficial lebih dulu.
    // Sinkronisasi Kirim harus membuat baris official TERPISAH — baris
    // unofficial tidak boleh direbut/diubah jalurnya.
    let user = User::factory().create().await.unwrap();
    let un = create!(Nomor {
        nomor: "6281234567890",
        jalur: "unofficial",
        status: "connected",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    buat_koneksi(&app, &user).await;
    app.get("/api/nomor").acting_as(&user).await.assert_ok();
    let segar = Nomor::find(un.id).await.unwrap().unwrap();
    assert_eq!(segar.jalur, "unofficial");
    assert_eq!(segar.status, "connected");
    assert!(segar.koneksi_kirim_id.is_none());
    let semua = Nomor::query().get().await.unwrap();
    assert_eq!(semua.len(), 2);
    let off = semua.iter().find(|n| n.jalur == "official").unwrap();
    assert_eq!(off.status, "terhubung");
    assert!(off.koneksi_kirim_id.is_some());
}

#[laravel::test]
async fn butuh_login(app: Application) {
    app.get("/api/nomor").await.assert_status(401);
    app.patch("/api/nomor/1")
        .json(serde_json::json!({ "label": "x" }))
        .await
        .assert_status(401);
}
