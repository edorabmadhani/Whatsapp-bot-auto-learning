use laravel::model::{create, update};
use laravel::testing::prelude::*;

use app::models::{AnggotaUsaha, Paket, Pengaturan, Usaha, User};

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

/// Pendaftaran default tertutup (beta); tes alur pendaftaran membukanya.
async fn buka_pendaftaran() {
    Pengaturan::simpan("pendaftaran", "terbuka").await.unwrap();
}

#[laravel::test]
async fn onboarding_trial_starter_dan_owner(app: Application) {
    buka_pendaftaran().await;
    // Seed paket dari migrasi 0035.
    let starter = Paket::berdasarkan_nama("Starter").await.unwrap().unwrap();
    assert_eq!(starter.limit_nomor, 1);

    let user = User::factory().create().await.unwrap();
    app.get("/api/usaha").acting_as(&user).await.assert_ok().assert_json_path("data.total", 0);

    app.post("/api/onboarding/usaha")
        .acting_as(&user)
        .json(serde_json::json!({ "nama": "Cuci Mobil", "setuju_tos": true }))
        .await
        .assert_created()
        .assert_json_path("data.slug", "cuci-mobil")
        .assert_json_path("data.status_tenant", "trial")
        .assert_json_path("data.paket_id", starter.id);

    let usaha = Usaha::first_where(Usaha::slug.eq("cuci-mobil")).await.unwrap().unwrap();
    assert!(usaha.trial_berakhir_pada.is_some());
    let anggota = AnggotaUsaha::first_where(
        AnggotaUsaha::usaha_id.eq(usaha.id) & AnggotaUsaha::user_id.eq(user.id),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(anggota.peran, "owner");

    // Onboarding kedua ditolak, tidak membuat duplikat.
    app.post("/api/onboarding/usaha")
        .acting_as(&user)
        .json(serde_json::json!({ "nama": "Duplikat" }))
        .await
        .assert_status(422);
    assert_eq!(Usaha::query().count().await.unwrap(), 1);

    app.get("/api/auth/saya")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.peran_platform", "pengguna")
        .assert_json_path("data.membership.0.usaha_id", usaha.id)
        .assert_json_path("data.membership.0.peran", "owner");
}

#[laravel::test]
async fn isolasi_usaha_antar_tenant(app: Application) {
    buka_pendaftaran().await;
    let a = User::factory().create().await.unwrap();
    let b = User::factory().create().await.unwrap();
    app.post("/api/onboarding/usaha")
        .acting_as(&a)
        .json(serde_json::json!({ "nama": "Usaha A", "setuju_tos": true }))
        .await
        .assert_created();
    app.post("/api/onboarding/usaha")
        .acting_as(&b)
        .json(serde_json::json!({ "nama": "Usaha B", "setuju_tos": true }))
        .await
        .assert_created();
    let usaha_b = Usaha::first_where(Usaha::slug.eq("usaha-b")).await.unwrap().unwrap();

    app.get("/api/usaha")
        .acting_as(&a)
        .await
        .assert_ok()
        .assert_json_path("data.total", 1)
        .assert_json_path("data.items.0.nama", "Usaha A");

    // Tenant lain: 404, bukan 403, dan data tidak berubah.
    app.patch(&format!("/api/usaha/{}", usaha_b.id))
        .acting_as(&a)
        .json(serde_json::json!({ "nama": "Dibajak" }))
        .await
        .assert_status(404);
    app.delete(&format!("/api/usaha/{}", usaha_b.id))
        .acting_as(&a)
        .await
        .assert_status(404);
    let tetap = Usaha::find(usaha_b.id).await.unwrap().unwrap();
    assert_eq!(tetap.nama, "Usaha B");
}

#[laravel::test]
async fn staf_tidak_bisa_ubah_admin_bisa(app: Application) {
    buka_pendaftaran().await;
    let owner = User::factory().create().await.unwrap();
    app.post("/api/onboarding/usaha")
        .acting_as(&owner)
        .json(serde_json::json!({ "nama": "Toko", "setuju_tos": true }))
        .await
        .assert_created();
    let usaha = Usaha::first_where(Usaha::slug.eq("toko")).await.unwrap().unwrap();

    let staf = User::factory().create().await.unwrap();
    create!(AnggotaUsaha {
        usaha_id: usaha.id,
        user_id: staf.id,
        peran: "staf",
        status: "aktif",
    })
    .await
    .unwrap();
    app.patch(&format!("/api/usaha/{}", usaha.id))
        .acting_as(&staf)
        .json(serde_json::json!({ "nama": "Baru" }))
        .await
        .assert_status(404);

    let admin = User::factory().create().await.unwrap();
    create!(AnggotaUsaha {
        usaha_id: usaha.id,
        user_id: admin.id,
        peran: "admin",
        status: "aktif",
    })
    .await
    .unwrap();
    app.patch(&format!("/api/usaha/{}", usaha.id))
        .acting_as(&admin)
        .json(serde_json::json!({ "nama": "Toko Baru" }))
        .await
        .assert_ok()
        .assert_json_path("data.nama", "Toko Baru");
}

#[laravel::test]
async fn owner_bisa_tambah_usaha_dan_slug_unik(app: Application) {
    buka_pendaftaran().await;
    let user = User::factory().create().await.unwrap();
    Pengaturan::simpan("mode_usaha", "multi").await.unwrap();
    app.post("/api/usaha")
        .acting_as(&user)
        .json(serde_json::json!({ "nama": "Cuci Mobil", "setuju_tos": true }))
        .await
        .assert_created()
        .assert_json_path("data.slug", "cuci-mobil");
    app.post("/api/usaha")
        .acting_as(&user)
        .json(serde_json::json!({ "nama": "Cuci Mobil", "setuju_tos": true }))
        .await
        .assert_created()
        .assert_json_path("data.slug", "cuci-mobil-2");
    app.get("/api/usaha").acting_as(&user).await.assert_ok().assert_json_path("data.total", 2);
}

#[laravel::test]
async fn superadmin_buat_usaha_tanpa_tos_dan_tos_tidak_dicatat_atas_namanya(app: Application) {
    let admin = superadmin().await;
    Pengaturan::simpan("mode_usaha", "multi").await.unwrap();
    app.post("/api/usaha")
        .acting_as(&admin)
        .json(serde_json::json!({ "nama": "Cabang Dua" }))
        .await
        .assert_created();
    let segar = User::find(admin.id).await.unwrap().unwrap();
    assert!(segar.tos_disetujui_pada.is_none());
    app.get("/api/auth/saya")
        .acting_as(&segar)
        .await
        .assert_ok()
        .assert_json_path("data.tos_disetujui", false);

    // Pengguna biasa tetap wajib setuju; setelah setuju, /saya melaporkannya.
    buka_pendaftaran().await;
    let biasa = User::factory().create().await.unwrap();
    app.post("/api/usaha")
        .acting_as(&biasa)
        .json(serde_json::json!({ "nama": "Warung" }))
        .await
        .assert_status(422);
    app.post("/api/usaha")
        .acting_as(&biasa)
        .json(serde_json::json!({ "nama": "Warung", "setuju_tos": true }))
        .await
        .assert_created();
    let biasa = User::find(biasa.id).await.unwrap().unwrap();
    app.get("/api/auth/saya")
        .acting_as(&biasa)
        .await
        .assert_ok()
        .assert_json_path("data.tos_disetujui", true);
}

#[laravel::test]
async fn butuh_login(app: Application) {
    app.get("/api/usaha").await.assert_status(401);
    app.post("/api/usaha").json(serde_json::json!({ "nama": "X" })).await.assert_status(401);
    app.post("/api/onboarding/usaha").json(serde_json::json!({ "nama": "X" })).await.assert_status(401);
}
