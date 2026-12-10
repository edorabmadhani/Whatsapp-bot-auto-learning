//! Beta tertutup (Fase 6) dan operasi manual setelah MVP (Fase 7):
//! pendaftaran default tertutup + allowlist email, undangan tetap jalan,
//! aktivasi/perpanjangan manual oleh superadmin, daftar jatuh tempo.

use laravel::model::update;
use laravel::testing::prelude::*;
use serde_json::json;

use app::kuota;
use app::models::percakapan::dari_epoch;
use app::models::{AuditLog, Paket, Usaha, User};

async fn onboarding(app: &Application, user: &User, nama: &str) -> u16 {
    app.post("/api/onboarding/usaha")
        .acting_as(user)
        .json(json!({ "nama": nama, "setuju_tos": true }))
        .await
        .status()
        .as_u16()
}

#[laravel::test]
async fn pendaftaran_tertutup_default_allowlist_dan_buka(app: Application) {
    let admin = User::factory().superadmin().create().await.unwrap();
    let asing = User::factory().create().await.unwrap();
    let kawan = User::factory().create().await.unwrap();

    // Default (belum diatur) = tertutup: tidak ada usaha dibuat.
    assert_eq!(onboarding(&app, &asing, "Asing").await, 403);
    assert_eq!(Usaha::query().count().await.unwrap(), 0);
    app.get("/api/platform/pendaftaran")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_json_path("data.mode", "undangan");

    // Tenant/pengguna biasa tidak bisa melihat atau mengubah saklar.
    app.get("/api/platform/pendaftaran").acting_as(&asing).await.assert_status(404);
    app.put("/api/platform/pendaftaran")
        .acting_as(&asing)
        .json(json!({ "mode": "terbuka" }))
        .await
        .assert_status(404);
    assert_eq!(onboarding(&app, &asing, "Asing").await, 403);

    // Validasi input.
    app.put("/api/platform/pendaftaran")
        .acting_as(&admin)
        .json(json!({ "mode": "bebas" }))
        .await
        .assert_status(422);
    app.put("/api/platform/pendaftaran")
        .acting_as(&admin)
        .json(json!({ "email_diizinkan": ["bukan-email"] }))
        .await
        .assert_status(422);

    // Allowlist (tidak peka huruf besar/kecil): hanya kawan yang lolos.
    app.put("/api/platform/pendaftaran")
        .acting_as(&admin)
        .json(json!({ "email_diizinkan": [kawan.email.to_uppercase()] }))
        .await
        .assert_ok()
        .assert_json_path("data.email_diizinkan.0", kawan.email.to_lowercase());
    assert_eq!(onboarding(&app, &kawan, "Kawan").await, 201);
    assert_eq!(onboarding(&app, &asing, "Asing").await, 403);
    assert_eq!(Usaha::query().count().await.unwrap(), 1);

    // Mode terbuka: siapa saja boleh; ditutup lagi: kembali 403.
    app.put("/api/platform/pendaftaran")
        .acting_as(&admin)
        .json(json!({ "mode": "terbuka" }))
        .await
        .assert_ok();
    assert_eq!(onboarding(&app, &asing, "Asing").await, 201);
    let lain = User::factory().create().await.unwrap();
    app.put("/api/platform/pendaftaran")
        .acting_as(&admin)
        .json(json!({ "mode": "undangan" }))
        .await
        .assert_ok();
    assert_eq!(onboarding(&app, &lain, "Lain").await, 403);

    let jejak = AuditLog::query()
        .filter(AuditLog::aksi.eq("platform.pendaftaran_ubah"))
        .get()
        .await
        .unwrap();
    assert_eq!(jejak.len(), 3);
}

#[laravel::test]
async fn pemilik_lama_tidak_bisa_membuat_usaha_tambahan_saat_tertutup(app: Application) {
    let admin = User::factory().superadmin().create().await.unwrap();
    let owner = User::factory().create().await.unwrap();
    app.put("/api/platform/pendaftaran")
        .acting_as(&admin)
        .json(json!({ "email_diizinkan": [owner.email.clone()] }))
        .await
        .assert_ok();
    assert_eq!(onboarding(&app, &owner, "Satu").await, 201);
    // Dicabut dari allowlist → usaha kedua ditolak, usaha pertama tetap utuh.
    app.put("/api/platform/pendaftaran")
        .acting_as(&admin)
        .json(json!({ "email_diizinkan": [] }))
        .await
        .assert_ok();
    app.post("/api/usaha")
        .acting_as(&owner)
        .json(json!({ "nama": "Dua", "setuju_tos": true }))
        .await
        .assert_status(403);
    assert_eq!(Usaha::query().count().await.unwrap(), 1);
    app.get("/api/usaha").acting_as(&owner).await.assert_ok().assert_json_path("data.total", 1);
}

#[laravel::test]
async fn undangan_anggota_tetap_jalan_saat_pendaftaran_tertutup(app: Application) {
    let admin = User::factory().superadmin().create().await.unwrap();
    let owner = User::factory().create().await.unwrap();
    let karyawan = User::factory().create().await.unwrap();
    app.put("/api/platform/pendaftaran")
        .acting_as(&admin)
        .json(json!({ "email_diizinkan": [owner.email.clone()] }))
        .await
        .assert_ok();
    assert_eq!(onboarding(&app, &owner, "Beta Satu").await, 201);
    let usaha = Usaha::first_where(Usaha::slug.eq("beta-satu")).await.unwrap().unwrap();

    // Karyawan tidak boleh mendaftar sendiri, tapi bisa menerima undangan owner.
    assert_eq!(onboarding(&app, &karyawan, "Karyawan").await, 403);
    let r = app
        .post(&format!("/api/usaha/{}/undangan", usaha.id))
        .acting_as(&owner)
        .json(json!({ "email": karyawan.email, "peran": "staf" }))
        .await;
    r.assert_created();
    let token = r.json()["data"]["token"].as_str().unwrap().to_owned();
    app.post("/api/undangan/terima")
        .acting_as(&karyawan)
        .json(json!({ "token": token }))
        .await
        .assert_ok()
        .assert_json_path("data.peran", "staf");
    app.get("/api/usaha").acting_as(&karyawan).await.assert_ok().assert_json_path("data.total", 1);
}

#[laravel::test]
async fn perjalanan_beta_trial_aktivasi_manual_kedaluwarsa_perpanjang(app: Application) {
    let admin = User::factory().superadmin().create().await.unwrap();
    let owner = User::factory().create().await.unwrap();
    app.put("/api/platform/pendaftaran")
        .acting_as(&admin)
        .json(json!({ "email_diizinkan": [owner.email.clone()] }))
        .await
        .assert_ok();
    assert_eq!(onboarding(&app, &owner, "Warung Beta").await, 201);
    let usaha = Usaha::first_where(Usaha::slug.eq("warung-beta")).await.unwrap().unwrap();
    assert_eq!(usaha.status_tenant, "trial");
    assert!(!kuota::terbatas(&usaha, kuota_sekarang()));

    // Pemilik platform menerima pembayaran di luar sistem → aktifkan 30 hari + paket Pro.
    let pro = Paket::berdasarkan_nama("Pro").await.unwrap().unwrap();
    app.patch(&format!("/api/platform/tenant/{}", usaha.id))
        .acting_as(&admin)
        .json(json!({ "paket_id": pro.id, "perpanjang_langganan_hari": 30 }))
        .await
        .assert_ok()
        .assert_json_path("data.status_tenant", "aktif")
        .assert_json_path("data.paket.nama", "Pro")
        .assert_json_path("data.mode_terbatas", false);

    // Jatuh tempo 7 hari: belum masuk daftar; 45 hari: masuk.
    let r = app.get("/api/platform/jatuh-tempo?hari=7").acting_as(&admin).await;
    r.assert_ok();
    assert_eq!(r.json()["data"]["total"], 0);
    let r = app.get("/api/platform/jatuh-tempo?hari=45").acting_as(&admin).await;
    r.assert_ok();
    assert_eq!(r.json()["data"]["total"], 1);
    assert_eq!(r.json()["data"]["items"][0]["owner"][0], owner.email);

    // Pelanggan tidak bisa melihat daftar penagihan.
    app.get("/api/platform/jatuh-tempo?hari=45").acting_as(&owner).await.assert_status(404);

    // Langganan lewat → mode terbatas, data tetap ada, daftar jatuh tempo menandainya.
    let mut u = Usaha::find(usaha.id).await.unwrap().unwrap();
    update!(u { langganan_berakhir_pada: Some(dari_epoch(kuota_sekarang() - 86_400)) }).await.unwrap();
    let u = Usaha::find(usaha.id).await.unwrap().unwrap();
    assert!(kuota::terbatas(&u, kuota_sekarang()));
    let r = app.get("/api/platform/jatuh-tempo?hari=7").acting_as(&admin).await;
    r.assert_ok();
    assert_eq!(r.json()["data"]["items"][0]["mode_terbatas"], true);
    assert_eq!(Usaha::query().count().await.unwrap(), 1);

    // Perpanjang manual → layanan pulih.
    app.patch(&format!("/api/platform/tenant/{}", usaha.id))
        .acting_as(&admin)
        .json(json!({ "perpanjang_langganan_hari": 30 }))
        .await
        .assert_ok()
        .assert_json_path("data.mode_terbatas", false);
    let u = Usaha::find(usaha.id).await.unwrap().unwrap();
    assert!(!kuota::terbatas(&u, kuota_sekarang()));
    let jejak = AuditLog::query()
        .filter(AuditLog::aksi.eq("platform.tenant_ubah"))
        .get()
        .await
        .unwrap();
    assert_eq!(jejak.len(), 2);
}

fn kuota_sekarang() -> i64 {
    laravel::now().timestamp().as_second()
}

#[laravel::test]
async fn daftar_pengguna_platform_menampilkan_yang_belum_punya_usaha(app: Application) {
    let admin = User::factory().superadmin().create().await.unwrap();
    let menunggu = User::factory().create().await.unwrap();
    let owner = User::factory().create().await.unwrap();
    app.put("/api/platform/pendaftaran")
        .acting_as(&admin)
        .json(json!({ "email_diizinkan": [owner.email.clone()] }))
        .await
        .assert_ok();
    assert_eq!(onboarding(&app, &owner, "Punya Usaha").await, 201);
    // `menunggu` register tapi pendaftaran tertutup: belum punya usaha.
    assert_eq!(onboarding(&app, &menunggu, "Menunggu").await, 403);

    // Superadmin melihat semua pengguna, termasuk yang belum punya usaha.
    let r = app.get("/api/platform/pengguna?per_halaman=100").acting_as(&admin).await;
    r.assert_ok();
    assert_eq!(r.json()["data"]["total"], 3);
    let items = r.json()["data"]["items"].as_array().unwrap().clone();
    let baris_menunggu = items.iter().find(|i| i["email"] == menunggu.email).unwrap();
    assert_eq!(baris_menunggu["usaha"].as_array().unwrap().len(), 0);
    assert_eq!(baris_menunggu["superadmin_platform"], false);
    assert!(baris_menunggu["terdaftar_pada"].as_i64().unwrap() > 0);
    let baris_owner = items.iter().find(|i| i["email"] == owner.email).unwrap();
    assert_eq!(baris_owner["usaha"][0]["nama"], "Punya Usaha");
    assert_eq!(baris_owner["usaha"][0]["peran"], "owner");
    let baris_admin = items.iter().find(|i| i["email"] == admin.email).unwrap();
    assert_eq!(baris_admin["superadmin_platform"], true);

    // Pencarian email/nama.
    let r = app
        .get(&format!("/api/platform/pengguna?cari={}", menunggu.email))
        .acting_as(&admin)
        .await;
    r.assert_ok();
    assert_eq!(r.json()["data"]["total"], 1);

    // Tenant/pengguna biasa tidak bisa mengakses; email orang lain tidak bocor.
    app.get("/api/platform/pengguna").acting_as(&owner).await.assert_status(404);
    app.get("/api/platform/pengguna").acting_as(&menunggu).await.assert_status(404);
}

#[laravel::test]
async fn ringkasan_platform_kpi_satu_layar(app: Application) {
    let admin = User::factory().superadmin().create().await.unwrap();
    let menunggu = User::factory().create().await.unwrap();
    let owner = User::factory().create().await.unwrap();
    app.put("/api/platform/pendaftaran")
        .acting_as(&admin)
        .json(json!({ "email_diizinkan": [owner.email.clone()] }))
        .await
        .assert_ok();
    assert_eq!(onboarding(&app, &owner, "Punya Usaha").await, 201);

    let r = app.get("/api/platform/ringkasan").acting_as(&admin).await;
    r.assert_ok();
    let d = &r.json()["data"];
    assert_eq!(d["pengguna"]["total"], 3);
    assert_eq!(d["pengguna"]["superadmin"], 1);
    assert_eq!(d["pengguna"]["belum_punya_usaha"], 1);
    // Menunggu = belum punya usaha DAN tidak di allowlist (mode tertutup).
    assert_eq!(d["pengguna"]["menunggu_persetujuan"], 1);
    assert_eq!(d["tenant"]["total"], 1);
    assert_eq!(d["tenant"]["trial_aktif"], 1);
    // Harga paket belum diatur: MRR diketahui 0, dilaporkan jujur.
    assert_eq!(d["keuangan"]["mrr_diketahui"], 0);
    assert!(d["keuangan"]["paket_tanpa_harga"].as_u64().unwrap() >= 1);
    assert_eq!(d["sistem"]["mode_pendaftaran"], "undangan");
    assert_eq!(d["sistem"]["allowlist"], 1);

    // Bukan superadmin tidak bisa melihat KPI platform.
    app.get("/api/platform/ringkasan").acting_as(&owner).await.assert_status(404);
    app.get("/api/platform/ringkasan").acting_as(&menunggu).await.assert_status(404);
}
