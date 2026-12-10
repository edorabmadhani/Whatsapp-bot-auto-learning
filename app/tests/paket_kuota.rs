//! Paket, limit, pemakaian, mode terbatas, undangan anggota, dan
//! aktivasi manual superadmin (Fase 1/3/4/7).

use std::sync::{Arc, Mutex};

use laravel::http::client;
use laravel::http::client::Attachment;
use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::json;

use app::kuota;
use app::models::percakapan::dari_epoch;
use app::models::{
    AnggotaUsaha, AuditLog, BankJawaban, KoneksiKirim, Nomor, Paket, PemakaianBulanan, Percakapan, Pesan, Undangan,
    Usaha, User,
};

async fn tenant(app: &Application, nama: &str) -> (User, Usaha) {
    app::models::Pengaturan::simpan("pendaftaran", "terbuka").await.unwrap();
    let user = User::factory().create().await.unwrap();
    app.post("/api/onboarding/usaha")
        .acting_as(&user)
        .json(json!({ "nama": nama, "setuju_tos": true }))
        .await
        .assert_created();
    let usaha = Usaha::first_where(Usaha::slug.eq(nama.to_lowercase().as_str()))
        .await
        .unwrap()
        .unwrap();
    (user, usaha)
}

async fn paket(nama: &str) -> Paket {
    Paket::berdasarkan_nama(nama).await.unwrap().unwrap()
}

fn profil(nomor_tampil: &str) -> serde_json::Value {
    json!({"success":true,"data":{"phone":{"display_phone_number":nomor_tampil},"scopes":["messages:send"]}})
}

/// Fake API Kirim yang memberi id pesan berbeda tiap pengiriman.
fn fake_kirim_id_unik() -> client::HttpFake {
    let urut = Arc::new(Mutex::new(0u64));
    client::fake().with("api.kirim.ozolab.id/v1/messages", move |_req: &client::Request| {
        let mut n = urut.lock().unwrap();
        *n += 1;
        client::response().json(json!({ "success": true, "data": { "id": format!("wamid.keluar.{n}") } }))
    })
}

#[laravel::test]
async fn limit_nomor_paket_starter_lalu_naik_paket_manual(app: Application) {
    let (owner, usaha) = tenant(&app, "Alfa").await;
    let admin = User::factory().superadmin().create().await.unwrap();

    // Starter = 1 nomor. Nomor pertama lewat koneksi Kirim: 201.
    let _http = client::fake().with("api.kirim.ozolab.id/v1/me", client::response().json(profil("+62 812-1111-0001")));
    app.post("/api/kirim")
        .acting_as(&owner)
        .json(json!({ "api_key": "kir_test_0001" }))
        .await
        .assert_created();
    assert_eq!(kuota::jumlah_nomor(usaha.id).await, 1);

    // Nomor kedua: batas paket tercapai → 402, tidak tersimpan.
    let _http2 = client::fake().with("api.kirim.ozolab.id/v1/me", client::response().json(profil("+62 812-1111-0002")));
    app.post("/api/kirim")
        .acting_as(&owner)
        .json(json!({ "api_key": "kir_test_0002" }))
        .await
        .assert_status(402);
    assert_eq!(kuota::jumlah_nomor(usaha.id).await, 1);
    assert_eq!(KoneksiKirim::query().count().await.unwrap(), 1);

    // Tenant tidak bisa menaikkan paketnya sendiri.
    let pro = paket("Pro").await;
    app.patch(&format!("/api/platform/tenant/{}", usaha.id))
        .acting_as(&owner)
        .json(json!({ "paket_id": pro.id }))
        .await
        .assert_status(404);

    // Superadmin menaikkan paket manual → nomor kedua lolos.
    app.patch(&format!("/api/platform/tenant/{}", usaha.id))
        .acting_as(&admin)
        .json(json!({ "paket_id": pro.id }))
        .await
        .assert_ok()
        .assert_json_path("data.paket.nama", "Pro");
    app.post("/api/kirim")
        .acting_as(&owner)
        .json(json!({ "api_key": "kir_test_0002" }))
        .await
        .assert_created();
    let jejak = AuditLog::query()
        .filter(AuditLog::aksi.eq("platform.tenant_ubah"))
        .get()
        .await
        .unwrap();
    assert_eq!(jejak.len(), 1);
    assert_eq!(jejak[0].usaha_id, Some(usaha.id));
}

#[laravel::test]
async fn limit_dokumen_paket_402(app: Application) {
    let (owner, usaha) = tenant(&app, "Alfa").await;
    let mut starter = paket("Starter").await;
    update!(starter { limit_dokumen: 1 }).await.unwrap();

    let unggah = |isi: &'static str, nama: &'static str| {
        let app = &app;
        let owner = &owner;
        async move {
            app.post("/api/dokumen")
                .acting_as(owner)
                .form(json!({ "usaha_id": usaha.id }))
                .attach("berkas", Attachment::from_data(isi.as_bytes().to_vec(), nama))
                .await
        }
    };
    unggah("isi dokumen pertama yang cukup panjang untuk uji", "satu.txt").await.assert_created();
    unggah("isi dokumen kedua yang berbeda dari yang pertama", "dua.txt").await.assert_status(402);
    assert_eq!(kuota::jumlah_dokumen(usaha.id).await, 1);
}

#[laravel::test]
async fn limit_anggota_dan_alur_undangan_aman(app: Application) {
    let (owner, usaha) = tenant(&app, "Alfa").await;
    let calon = User::factory().create().await.unwrap();
    let orang_lain = User::factory().create().await.unwrap();

    // Staf biasa tidak boleh mengundang.
    let staf = User::factory().create().await.unwrap();
    create!(AnggotaUsaha { usaha_id: usaha.id, user_id: staf.id, peran: "staf", status: "aktif" })
        .await
        .unwrap();
    app.post(&format!("/api/usaha/{}/undangan", usaha.id))
        .acting_as(&staf)
        .json(json!({ "email": calon.email }))
        .await
        .assert_status(404);

    // Owner mengundang: token tampil SEKALI, di DB hanya hash.
    let r = app
        .post(&format!("/api/usaha/{}/undangan", usaha.id))
        .acting_as(&owner)
        .json(json!({ "email": calon.email, "peran": "admin" }))
        .await;
    r.assert_created();
    let token = r.json()["data"]["token"].as_str().unwrap().to_owned();
    let semua = Undangan::query().get().await.unwrap();
    assert_eq!(semua.len(), 1);
    assert_ne!(semua[0].token_hash, token);
    assert!(!semua[0].token_hash.contains(&token));
    // Daftar undangan tidak membuka token.
    let r = app.get(&format!("/api/usaha/{}/undangan", usaha.id)).acting_as(&owner).await;
    r.assert_ok();
    assert!(!r.json().to_string().contains(&token));

    // Akun dengan email lain tidak bisa memakai token itu.
    app.post("/api/undangan/terima")
        .acting_as(&orang_lain)
        .json(json!({ "token": token }))
        .await
        .assert_status(404);
    app.post("/api/undangan/terima")
        .acting_as(&calon)
        .json(json!({ "token": "token-ngawur" }))
        .await
        .assert_status(404);
    assert!(
        AnggotaUsaha::first_where(AnggotaUsaha::usaha_id.eq(usaha.id) & AnggotaUsaha::user_id.eq(orang_lain.id))
            .await
            .unwrap()
            .is_none()
    );

    // Email yang benar: jadi admin. Pemakaian kedua kali ditolak.
    app.post("/api/undangan/terima")
        .acting_as(&calon)
        .json(json!({ "token": token }))
        .await
        .assert_ok()
        .assert_json_path("data.peran", "admin");
    app.post("/api/undangan/terima")
        .acting_as(&calon)
        .json(json!({ "token": token }))
        .await
        .assert_status(404);

    // Starter = 3 anggota (owner, staf, calon) → undangan baru 402.
    let lagi = User::factory().create().await.unwrap();
    app.post(&format!("/api/usaha/{}/undangan", usaha.id))
        .acting_as(&owner)
        .json(json!({ "email": lagi.email }))
        .await
        .assert_status(402);

    // Undangan kedaluwarsa tidak berlaku.
    let mut pro = paket("Starter").await;
    update!(pro { limit_anggota: 10 }).await.unwrap();
    let r = app
        .post(&format!("/api/usaha/{}/undangan", usaha.id))
        .acting_as(&owner)
        .json(json!({ "email": lagi.email }))
        .await;
    r.assert_created();
    let tok2 = r.json()["data"]["token"].as_str().unwrap().to_owned();
    let mut u = Undangan::first_where(Undangan::email.eq(lagi.email.to_lowercase().as_str()))
        .await
        .unwrap()
        .unwrap();
    update!(u { kedaluwarsa_pada: dari_epoch(1_000_000) }).await.unwrap();
    app.post("/api/undangan/terima")
        .acting_as(&lagi)
        .json(json!({ "token": tok2 }))
        .await
        .assert_status(404);

    // Admin tidak bisa mengangkat/menurunkan owner; owner terakhir terlindungi.
    app.patch(&format!("/api/usaha/{}/anggota/{}", usaha.id, owner.id))
        .acting_as(&calon)
        .json(json!({ "peran": "staf" }))
        .await
        .assert_status(403);
    app.patch(&format!("/api/usaha/{}/anggota/{}", usaha.id, owner.id))
        .acting_as(&owner)
        .json(json!({ "peran": "staf" }))
        .await
        .assert_status(422);
    app.delete(&format!("/api/usaha/{}/anggota/{}", usaha.id, owner.id))
        .acting_as(&owner)
        .await
        .assert_status(422);
}

#[laravel::test]
async fn mode_terbatas_data_aman_ekspor_jalan_kirim_ditolak(app: Application) {
    let (owner, usaha) = tenant(&app, "Alfa").await;
    let k = create!(KoneksiKirim {
        nomor: "6281100000010",
        usaha_id: Some(usaha.id),
        api_key: "kir_test_alfa",
        webhook_secret: "secret-alfa",
        cakupan: "[]",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let nomor = Nomor::dari_koneksi(&k).await.unwrap();
    create!(BankJawaban {
        usaha_id: usaha.id,
        pemicu: "jam buka",
        jawaban: "Buka jam 9",
        aktif: true,
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let p = create!(Percakapan {
        nomor_id: nomor.id,
        usaha_id: Some(usaha.id),
        kontak: "628555000111",
        jendela_kedaluwarsa_pada: Some(dari_epoch(laravel::now().timestamp().as_second() + 3600)),
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let _http = fake_kirim_id_unik();

    // Aktif: kirim manual berhasil.
    app.post(&format!("/api/percakapan/{}/balas", p.id))
        .acting_as(&owner)
        .json(json!({ "isi": "halo" }))
        .await
        .assert_ok();

    // Trial habis → mode terbatas.
    let mut u = Usaha::find(usaha.id).await.unwrap().unwrap();
    update!(u { trial_berakhir_pada: Some(dari_epoch(1_000_000)) }).await.unwrap();
    let u = Usaha::find(usaha.id).await.unwrap().unwrap();
    assert!(kuota::terbatas(&u, kuota::sekarang_detik()));

    // Kirim ditolak 402, tidak ada pesan keluar baru.
    let keluar_sebelum = Pesan::query().filter(Pesan::arah.eq("keluar")).count().await.unwrap();
    app.post(&format!("/api/percakapan/{}/balas", p.id))
        .acting_as(&owner)
        .json(json!({ "isi": "halo lagi" }))
        .await
        .assert_status(402);
    assert_eq!(Pesan::query().filter(Pesan::arah.eq("keluar")).count().await.unwrap(), keluar_sebelum);
    // Pembuatan sumber daya baru ditolak.
    app.post("/api/kirim")
        .acting_as(&owner)
        .json(json!({ "api_key": "kir_test_baru" }))
        .await
        .assert_status(402);

    // Baca + ekspor tetap jalan; data tidak hilang.
    app.get("/api/bank").acting_as(&owner).await.assert_ok().assert_json_path("data.total", 1);
    app.get(&format!("/api/percakapan/{}", p.id)).acting_as(&owner).await.assert_ok();
    let r = app.get(&format!("/api/usaha/{}/ekspor", usaha.id)).acting_as(&owner).await;
    r.assert_ok();
    let teks = r.json().to_string();
    assert!(teks.contains("jam buka"));
    assert!(!teks.contains("kir_test_alfa"), "ekspor tidak boleh memuat kunci API");
    assert!(!teks.contains("secret-alfa"), "ekspor tidak boleh memuat webhook secret");
    // Ringkasan pemakaian menjelaskan mode terbatas.
    app.get(&format!("/api/usaha/{}/pemakaian", usaha.id))
        .acting_as(&owner)
        .await
        .assert_ok()
        .assert_json_path("data.mode_terbatas", true);

    // Superadmin memperpanjang manual → pulih tanpa kehilangan data.
    let admin = User::factory().superadmin().create().await.unwrap();
    app.patch(&format!("/api/platform/tenant/{}", usaha.id))
        .acting_as(&admin)
        .json(json!({ "status_tenant": "aktif", "perpanjang_langganan_hari": 30 }))
        .await
        .assert_ok()
        .assert_json_path("data.mode_terbatas", false);
    app.post(&format!("/api/percakapan/{}/balas", p.id))
        .acting_as(&owner)
        .json(json!({ "isi": "sudah pulih" }))
        .await
        .assert_ok();
    assert_eq!(BankJawaban::query().count().await.unwrap(), 1);
}

#[laravel::test]
async fn auto_reply_berhenti_di_mode_terbatas_dan_pemakaian_tercatat(app: Application) {
    // Dua tenant memakai alur webhook penuh: yang aktif dibalas + tercatat,
    // yang terbatas hanya dicatat pesan masuknya.
    let sekarang = laravel::now().timestamp().as_second();
    let terkirim = Arc::new(Mutex::new(Vec::new()));
    let _http = client::fake().with("api.kirim.ozolab.id/v1/messages", {
        let terkirim = terkirim.clone();
        move |req: &client::Request| {
            terkirim.lock().unwrap().push(req.data().clone());
            client::response().json(json!({ "success": true, "data": { "id": "wamid.keluar.x" } }))
        }
    });

    for (slug, nomor, secret, terbatas) in [
        ("aktif-co", "6281100000021", "secret-a", false),
        ("habis-co", "6281100000022", "secret-b", true),
    ] {
        let usaha = create!(Usaha {
            nama: slug,
            slug: slug,
            status_tenant: "aktif",
            langganan_berakhir_pada: Some(dari_epoch(if terbatas { 1_000_000 } else { sekarang + 86_400 * 30 })),
            dibuat_pada: laravel::now(),
        })
        .await
        .unwrap();
        let k = create!(KoneksiKirim {
            nomor: nomor,
            usaha_id: Some(usaha.id),
            api_key: "kir_test_x",
            webhook_secret: secret,
            cakupan: "[]",
            dibuat_pada: laravel::now(),
        })
        .await
        .unwrap();
        let mut n = Nomor::dari_koneksi(&k).await.unwrap();
        update!(n { auto_reply: true, aktif: true }).await.unwrap();
        create!(BankJawaban {
            usaha_id: usaha.id,
            pemicu: "harga potong rambut berapa",
            jawaban: "Rp30.000 kak",
            aktif: true,
            dibuat_pada: laravel::now(),
        })
        .await
        .unwrap();
        app.post("/webhook/kirim")
            .json(json!({
                "nomor": nomor,
                "secret": secret,
                "pesan": { "id": format!("m-{slug}"), "from": "628111222333", "text": { "body": "harga potong rambut berapa" }, "timestamp": sekarang }
            }))
            .await
            .assert_status(200);
    }
    // Hanya tenant aktif yang membalas.
    {
        let keluar = terkirim.lock().unwrap();
        assert_eq!(keluar.len(), 1, "hanya tenant aktif yang boleh membalas: {keluar:?}");
        assert_eq!(keluar[0]["text"]["body"].as_str(), Some("Rp30.000 kak"));
    }
    let aktif = Usaha::first_where(Usaha::slug.eq("aktif-co")).await.unwrap().unwrap();
    let habis = Usaha::first_where(Usaha::slug.eq("habis-co")).await.unwrap().unwrap();
    let periode = kuota::periode_sekarang();
    let pa = PemakaianBulanan::first_where(
        PemakaianBulanan::usaha_id.eq(aktif.id) & PemakaianBulanan::periode.eq(periode.as_str()),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!((pa.pesan_masuk, pa.pesan_keluar), (1, 1));
    // Tenant terbatas: pesan masuk tetap dicatat, tidak ada pesan keluar.
    let ph = PemakaianBulanan::first_where(
        PemakaianBulanan::usaha_id.eq(habis.id) & PemakaianBulanan::periode.eq(periode.as_str()),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!((ph.pesan_masuk, ph.pesan_keluar), (1, 0));
    assert_eq!(Pesan::query().filter(Pesan::arah.eq("masuk")).count().await.unwrap(), 2);
}

#[laravel::test]
async fn kuota_ai_platform_dibatasi_byok_tidak(app: Application) {
    let (_owner, usaha) = tenant(&app, "Alfa").await;
    let mut starter = paket("Starter").await;
    update!(starter { limit_ai_per_bulan: 2 }).await.unwrap();
    // Provider platform: 2 panggilan lalu habis; pemakaian tercatat.
    let platform = create!(app::models::ProviderAi {
        nama: "Platform AI",
        metode_auth: "api_key",
        status_koneksi: "terhubung",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    assert!(platform.usaha_id.is_none());
    kuota::pakai_ai(usaha.id, &platform).await.unwrap();
    kuota::pakai_ai(usaha.id, &platform).await.unwrap();
    let ditolak = kuota::pakai_ai(usaha.id, &platform).await.unwrap_err();
    assert!(ditolak.contains("Kuota AI platform"), "{ditolak}");
    let pakai = kuota::pemakaian(usaha.id, &kuota::periode_sekarang()).await.unwrap();
    assert_eq!(pakai.panggilan_ai, 2);
    // BYOK: memakai kunci tenant sendiri → tidak kena kuota platform.
    let byok = create!(app::models::ProviderAi {
        nama: "AI Sendiri",
        usaha_id: Some(usaha.id),
        metode_auth: "api_key",
        status_koneksi: "terhubung",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    kuota::pakai_ai(usaha.id, &byok).await.unwrap();
    // Mode terbatas menutup AI untuk keduanya.
    let mut u = Usaha::find(usaha.id).await.unwrap().unwrap();
    update!(u { status_tenant: "tunggakan" }).await.unwrap();
    assert!(kuota::pakai_ai(usaha.id, &byok).await.is_err());
}

#[laravel::test]
async fn hapus_usaha_oleh_tenant_bersifat_lunak_dan_hanya_owner(app: Application) {
    let (owner, usaha) = tenant(&app, "Alfa").await;
    let admin = User::factory().create().await.unwrap();
    create!(AnggotaUsaha { usaha_id: usaha.id, user_id: admin.id, peran: "admin", status: "aktif" })
        .await
        .unwrap();
    create!(BankJawaban {
        usaha_id: usaha.id,
        pemicu: "x",
        jawaban: "y",
        aktif: true,
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    // Admin bukan owner → tidak boleh menghapus usaha.
    app.delete(&format!("/api/usaha/{}", usaha.id)).acting_as(&admin).await.assert_status(404);
    assert!(Usaha::find(usaha.id).await.unwrap().unwrap().aktif);
    // Owner: hapus lunak — data tetap ada, usaha ditangguhkan.
    app.delete(&format!("/api/usaha/{}", usaha.id)).acting_as(&owner).await.assert_status(204);
    let u = Usaha::find(usaha.id).await.unwrap().unwrap();
    assert!(!u.aktif);
    assert_eq!(u.status_tenant, "ditangguhkan");
    assert_eq!(BankJawaban::query().count().await.unwrap(), 1);
}

#[laravel::test]
async fn onboarding_wajib_tos_dan_dibatasi(app: Application) {
    app::models::Pengaturan::simpan("pendaftaran", "terbuka").await.unwrap();
    let user = User::factory().create().await.unwrap();
    // Tanpa persetujuan ToS → 422, tidak ada usaha dibuat.
    app.post("/api/onboarding/usaha")
        .acting_as(&user)
        .json(json!({ "nama": "Tanpa Tos" }))
        .await
        .assert_status(422);
    assert_eq!(Usaha::query().count().await.unwrap(), 0);
    // Dengan ToS: dibuat dan waktu persetujuan tercatat.
    app.post("/api/onboarding/usaha")
        .acting_as(&user)
        .json(json!({ "nama": "Dengan Tos", "setuju_tos": true }))
        .await
        .assert_created();
    let segar = User::find(user.id).await.unwrap().unwrap();
    assert!(segar.tos_disetujui_pada.is_some());
    let jejak = AuditLog::query().filter(AuditLog::aksi.eq("usaha.buat")).get().await.unwrap();
    assert_eq!(jejak.len(), 1);
}

#[laravel::test]
async fn rate_limit_undangan_429(app: Application) {
    let (owner, usaha) = tenant(&app, "Alfa").await;
    let admin = User::factory().superadmin().create().await.unwrap();
    let pro = paket("Pro").await;
    app.patch(&format!("/api/platform/tenant/{}", usaha.id))
        .acting_as(&admin)
        .json(json!({ "paket_id": pro.id }))
        .await
        .assert_ok();
    for i in 0..20 {
        app.post(&format!("/api/usaha/{}/undangan", usaha.id))
            .acting_as(&owner)
            .json(json!({ "email": format!("calon{i}@contoh.id") }))
            .await
            .assert_created();
    }
    app.post(&format!("/api/usaha/{}/undangan", usaha.id))
        .acting_as(&owner)
        .json(json!({ "email": "calon99@contoh.id" }))
        .await
        .assert_status(429);
}

#[laravel::test]
async fn blast_pesan_identik_ke_banyak_kontak_ditahan(app: Application) {
    let (owner, mut usaha) = tenant(&app, "Alfa").await;
    // Tenant terverifikasi admin: ambang blast normal 8 kontak.
    update!(usaha { wa_terverifikasi_pada: laravel::now() }).await.unwrap();
    let k = create!(KoneksiKirim {
        nomor: "6281100000030",
        usaha_id: Some(usaha.id),
        api_key: "kir_test_blast",
        webhook_secret: "secret-blast",
        cakupan: "[]",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let nomor = Nomor::dari_koneksi(&k).await.unwrap();
    let _http = fake_kirim_id_unik();
    let buka = dari_epoch(laravel::now().timestamp().as_second() + 3600);
    let mut statuses = Vec::new();
    let mut pesan_galat = Vec::new();
    for i in 0..10 {
        let p = create!(Percakapan {
            nomor_id: nomor.id,
            usaha_id: Some(usaha.id),
            kontak: format!("62855500{i:04}"),
            jendela_kedaluwarsa_pada: Some(buka),
            dibuat_pada: laravel::now(),
        })
        .await
        .unwrap();
        let r = app
            .post(&format!("/api/percakapan/{}/balas", p.id))
            .acting_as(&owner)
            .json(json!({ "isi": "Promo besar hari ini, klik tautan sekarang!" }))
            .await;
        pesan_galat.push(r.json()["message"].to_string());
        statuses.push(r.json()["success"].as_bool().unwrap_or(false));
    }
    // Maks 8 kontak berbeda menerima teks identik dalam jendela waktu.
    assert_eq!(statuses.iter().filter(|s| **s).count(), 8, "{statuses:?} {pesan_galat:?}");
    let jejak = AuditLog::query().filter(AuditLog::aksi.eq("kirim.blast_ditahan")).count().await.unwrap();
    assert!(jejak >= 1);
}

#[laravel::test]
async fn webhook_palsu_dan_gateway_lewat_tunnel_ditolak(app: Application) {
    let k = create!(KoneksiKirim {
        nomor: "6281100000040",
        api_key: "kir_test_w",
        webhook_secret: "secret-asli",
        cakupan: "[]",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let _ = Nomor::dari_koneksi(&k).await.unwrap();
    let sekarang = laravel::now().timestamp().as_second();
    app.post("/webhook/kirim")
        .json(json!({
            "nomor": "6281100000040",
            "secret": "secret-palsu",
            "pesan": { "id": "m-palsu", "from": "628111222333", "text": { "body": "halo" }, "timestamp": sekarang }
        }))
        .await
        .assert_status(401);
    assert_eq!(Pesan::query().count().await.unwrap(), 0);
    // Endpoint internal gateway tidak boleh dijangkau lewat proxy publik
    // (header Cloudflare/X-Forwarded-For) walau token benar.
    app.post("/internal/gateway/pesan")
        .header("x-gateway-token", "token-uji-gateway")
        .header("cf-connecting-ip", "203.0.113.9")
        .json(json!({ "nomor": "6281100000040", "pengirim": "628111", "grup": false, "teks": "x", "waktu": 1, "id_eksternal": "e1" }))
        .await
        .assert_status(404);
    assert_eq!(Pesan::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn superadmin_menangguhkan_akun_dan_tenant(app: Application) {
    let (owner, usaha) = tenant(&app, "Alfa").await;
    let admin = User::factory().superadmin().create().await.unwrap();
    app.post(&format!("/api/platform/pengguna/{}/tangguhkan", owner.id))
        .acting_as(&admin)
        .json(json!({ "tangguhkan": true }))
        .await
        .assert_ok();
    // Akun ditangguhkan tidak bisa memakai API sama sekali.
    let ditangguhkan = User::find(owner.id).await.unwrap().unwrap();
    app.get("/api/usaha").acting_as(&ditangguhkan).await.assert_status(403);
    app.post(&format!("/api/platform/pengguna/{}/tangguhkan", owner.id))
        .acting_as(&admin)
        .json(json!({ "tangguhkan": false }))
        .await
        .assert_ok();
    let pulih = User::find(owner.id).await.unwrap().unwrap();
    app.get("/api/usaha").acting_as(&pulih).await.assert_ok();
    // Superadmin tidak bisa menangguhkan superadmin.
    app.post(&format!("/api/platform/pengguna/{}/tangguhkan", admin.id))
        .acting_as(&admin)
        .json(json!({ "tangguhkan": true }))
        .await
        .assert_status(422);
    // Penangguhan tenant → mode terbatas; daftar tenant memuat ringkasannya.
    app.patch(&format!("/api/platform/tenant/{}", usaha.id))
        .acting_as(&admin)
        .json(json!({ "status_tenant": "ditangguhkan" }))
        .await
        .assert_ok()
        .assert_json_path("data.mode_terbatas", true);
    app.get("/api/platform/tenant?cari=alfa")
        .acting_as(&admin)
        .await
        .assert_ok()
        .assert_json_path("data.total", 1)
        .assert_json_path("data.items.0.owner.0", owner.email.as_str());
    let aksi = AuditLog::query().get().await.unwrap();
    assert!(aksi.iter().any(|a| a.aksi == "platform.pengguna_tangguhkan"));
    assert!(aksi.iter().any(|a| a.aksi == "platform.tenant_ubah"));
}
