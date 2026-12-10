//! Perbaikan audit SaaS: status menunggu, notifikasi, invoice, funnel,
//! tiket bantuan, rate limit persisten, undangan kirim ulang, publik.

use laravel::testing::prelude::*;
use serde_json::json;

use app::models::{Invoice, Notifikasi, Pengingat, TiketBantuan, Usaha, User};

#[laravel::test]
async fn menunggu_persetujuan_notifikasi_dan_approve(app: Application) {
    let admin = User::factory().superadmin().create().await.unwrap();
    let baru = User::factory().create().await.unwrap();

    // Regression: user baru register muncul di daftar pengguna platform.
    app.get("/api/platform/pengguna")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_json_path("data.total", 2);

    // Onboarding tertutup: 403 jelas + notifikasi platform tercatat sekali.
    app.post("/api/onboarding/usaha")
        .acting_as(&baru)
        .json(json!({ "nama": "Baru", "setuju_tos": true }))
        .await
        .assert_status(403);
    app.post("/api/onboarding/usaha")
        .acting_as(&baru)
        .json(json!({ "nama": "Baru", "setuju_tos": true }))
        .await
        .assert_status(403);
    let notif = Notifikasi::query()
        .filter(Notifikasi::jenis.eq("user_menunggu"))
        .get()
        .await
        .unwrap();
    assert_eq!(notif.len(), 1);

    // Status menunggu bisa di-polling tanpa login ulang.
    app.get("/api/saya/status-pendaftaran")
        .acting_as(&baru)
        .await
        .assert_ok()
        .assert_json_path("data.status", "menunggu_persetujuan");

    // Approve lewat allowlist: user dapat notifikasi + status berubah.
    app.put("/api/platform/pendaftaran")
        .acting_as(&admin)
        .json(json!({ "email_diizinkan": [baru.email.clone()] }))
        .await
        .assert_ok();
    app.get("/api/saya/status-pendaftaran")
        .acting_as(&baru)
        .await
        .assert_ok()
        .assert_json_path("data.status", "diizinkan");
    app.get("/api/saya/notifikasi")
        .acting_as(&baru)
        .await
        .assert_ok()
        .assert_json_path("data.belum_dibaca", 1);

    // Onboarding sukses: ToS versi tersimpan + selamat datang tercatat.
    app.post("/api/onboarding/usaha")
        .acting_as(&baru)
        .json(json!({ "nama": "Baru", "setuju_tos": true }))
        .await
        .assert_status(201);
    let segar = User::find(baru.id).await.unwrap().unwrap();
    assert!(segar.tos_versi.is_some());
    assert_eq!(
        Pengingat::query()
            .filter(Pengingat::jenis.eq("selamat_datang"))
            .count()
            .await
            .unwrap(),
        1
    );
}

#[laravel::test]
async fn publik_paket_status_bantuan_dan_funnel(app: Application) {
    let admin = User::factory().superadmin().create().await.unwrap();

    app.get("/api/publik/paket").await.assert_ok();
    app.get("/api/publik/status")
        .await
        .assert_ok()
        .assert_json_path("data.pendaftaran", "beta_tertutup");

    app.post("/api/publik/bantuan")
        .json(json!({ "nama": "Tamu", "email": "tamu@contoh.id", "subjek": "Tanya", "pesan": "Halo" }))
        .await
        .assert_status(201);
    assert_eq!(TiketBantuan::query().count().await.unwrap(), 1);

    app.get("/api/platform/tiket").acting_as(&admin).await.assert_ok();
    app.get("/api/platform/funnel")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_json_path("data.terdaftar", 0);
    // Tanpa login: API platform tetap 401.
    app.get("/api/platform/funnel").await.assert_status(401);
}

#[laravel::test]
async fn invoice_manual_dan_harga_paket(app: Application) {
    let admin = User::factory().superadmin().create().await.unwrap();
    let owner = User::factory().create().await.unwrap();
    app.put("/api/platform/pendaftaran")
        .acting_as(&admin)
        .json(json!({ "email_diizinkan": [owner.email.clone()] }))
        .await
        .assert_ok();
    app.post("/api/onboarding/usaha")
        .acting_as(&owner)
        .json(json!({ "nama": "Toko", "setuju_tos": true }))
        .await
        .assert_status(201);
    let usaha = Usaha::query().get().await.unwrap().remove(0);

    app.post("/api/platform/invoice")
        .acting_as(&admin)
        .json(json!({ "usaha_id": usaha.id, "hari": 30 }))
        .await
        .assert_status(201)
        .assert_json_path("data.status", "terbit");
    let inv = Invoice::query().get().await.unwrap().remove(0);
    // Harga belum dikonfigurasi: jumlah kosong, bukan angka karangan.
    assert!(inv.jumlah.is_none());
    app.patch(&format!("/api/platform/invoice/{}", inv.id))
        .acting_as(&admin)
        .json(json!({ "status": "lunas" }))
        .await
        .assert_ok()
        .assert_json_path("data.status", "lunas");
}

#[laravel::test]
async fn rate_limit_persisten_dan_undangan_kirim_ulang(app: Application) {
    // Rate limit persisten: hitungan tersimpan di DB (tahan restart).
    for _ in 0..3 {
        assert!(app::batas::izinkan_persisten("tes:audit", 3, std::time::Duration::from_secs(600)).await);
    }
    assert!(!app::batas::izinkan_persisten("tes:audit", 3, std::time::Duration::from_secs(600)).await);

    let admin = User::factory().superadmin().create().await.unwrap();
    let owner = User::factory().create().await.unwrap();
    app.put("/api/platform/pendaftaran")
        .acting_as(&admin)
        .json(json!({ "email_diizinkan": [owner.email.clone()] }))
        .await
        .assert_ok();
    app.post("/api/onboarding/usaha")
        .acting_as(&owner)
        .json(json!({ "nama": "Toko", "setuju_tos": true }))
        .await
        .assert_status(201);
    let usaha = Usaha::query().get().await.unwrap().remove(0);

    let buat = app
        .post(&format!("/api/usaha/{}/undangan", usaha.id))
        .acting_as(&owner)
        .json(json!({ "email": "staf@contoh.id", "peran": "staf" }))
        .await;
    buat.assert_status(201);
    let undangan_id = app::models::Undangan::query().get().await.unwrap().remove(0).id;
    app.post(&format!("/api/usaha/{}/undangan/{}/kirim-ulang", usaha.id, undangan_id))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_json_path("data.jumlah_kirim", 2)
        .assert_json_path("data.status", "menunggu");
}
