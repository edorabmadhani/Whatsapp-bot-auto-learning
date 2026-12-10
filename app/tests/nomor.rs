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
    let user = User::factory().superadmin().create().await.unwrap();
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
    let user = User::factory().superadmin().create().await.unwrap();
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

async fn buat_usaha_lain(app: &Application, user: &User, nama: &str) -> Usaha {
    app.post("/api/usaha")
        .acting_as(user)
        .json(serde_json::json!({ "nama": nama }))
        .await
        .assert_created();
    Usaha::first_where(Usaha::nama.eq(nama)).await.unwrap().unwrap()
}

async fn nomor_satu(app: &Application, user: &User) -> Nomor {
    buat_koneksi(app, user).await;
    app.get("/api/nomor").acting_as(user).await.assert_ok();
    Nomor::query().get().await.unwrap().into_iter().next().unwrap()
}

#[laravel::test]
async fn multi_usaha_tempel_utama_dan_lepas(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    Pengaturan::simpan("mode_usaha", "multi").await.unwrap();
    let utama = Usaha::utama().await.unwrap();
    let b = buat_usaha_lain(&app, &user, "Barbershop").await;
    let c = buat_usaha_lain(&app, &user, "Kopi Sore").await;
    let n = nomor_satu(&app, &user).await;

    // Tempel dua usaha, B jadi utama: payload memuat daftar + utama,
    // dan usaha_id (cermin) mengikuti utama.
    app.patch(&format!("/api/nomor/{}", n.id))
        .acting_as(&user)
        .json(serde_json::json!({ "usaha_ids": [utama.id, b.id], "usaha_utama_id": b.id }))
        .await
        .assert_ok()
        .assert_json_path("data.usaha_id", b.id)
        .assert_json_path("data.usaha.0.id", b.id)
        .assert_json_path("data.usaha.0.utama", true)
        .assert_json_path("data.usaha.0.nama", "Barbershop")
        .assert_json_path("data.usaha.1.id", utama.id)
        .assert_json_path("data.usaha.1.utama", false);

    // Ganti utama ke usaha pertama tanpa mengubah himpunan.
    app.patch(&format!("/api/nomor/{}", n.id))
        .acting_as(&user)
        .json(serde_json::json!({ "usaha_ids": [utama.id, b.id], "usaha_utama_id": utama.id }))
        .await
        .assert_ok()
        .assert_json_path("data.usaha_id", utama.id);

    // Lepas B, tambah C, utama tidak disebut → utama lama (usaha
    // pertama) dipertahankan karena masih anggota himpunan.
    app.patch(&format!("/api/nomor/{}", n.id))
        .acting_as(&user)
        .json(serde_json::json!({ "usaha_ids": [utama.id, c.id] }))
        .await
        .assert_ok()
        .assert_json_path("data.usaha_id", utama.id)
        .assert_json_path("data.usaha.1.id", c.id);

    // Kosongkan semua: "Belum ditempel", cermin NULL, pivot kosong.
    app.patch(&format!("/api/nomor/{}", n.id))
        .acting_as(&user)
        .json(serde_json::json!({ "usaha_ids": [] }))
        .await
        .assert_ok()
        .assert_json_path("data.usaha_id", serde_json::Value::Null);
    let n = Nomor::find(n.id).await.unwrap().unwrap();
    assert!(n.daftar_usaha().await.unwrap().is_empty());
}

#[laravel::test]
async fn multi_usaha_validasi_422(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    Pengaturan::simpan("mode_usaha", "multi").await.unwrap();
    let utama = Usaha::utama().await.unwrap();
    let b = buat_usaha_lain(&app, &user, "Barbershop").await;
    let n = nomor_satu(&app, &user).await;

    // Utama di luar himpunan → 422.
    let r = app
        .patch(&format!("/api/nomor/{}", n.id))
        .acting_as(&user)
        .json(serde_json::json!({ "usaha_ids": [utama.id], "usaha_utama_id": b.id }))
        .await;
    r.assert_status(422);
    // Usaha tidak dikenal di dalam himpunan → 422.
    let r = app
        .patch(&format!("/api/nomor/{}", n.id))
        .acting_as(&user)
        .json(serde_json::json!({ "usaha_ids": [utama.id, 999_999] }))
        .await;
    r.assert_status(422);
    // Keadaan tidak berubah oleh dua penolakan di atas.
    app.get("/api/nomor")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.items.0.usaha_id", serde_json::Value::Null);
}

#[laravel::test]
async fn usaha_tidak_ada_422(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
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
    let user = User::factory().superadmin().create().await.unwrap();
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
    let user = User::factory().superadmin().create().await.unwrap();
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
    let user = User::factory().superadmin().create().await.unwrap();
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
    let user = User::factory().superadmin().create().await.unwrap();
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
