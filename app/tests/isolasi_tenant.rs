//! Isolasi tenant (Fase 2): tenant A tidak bisa membaca, mengubah,
//! menghapus, mengirim, atau memakai rahasia tenant B lewat ID tebakan.
//! Tiap tes membangun dua tenant lewat alur onboarding sungguhan.

use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use app::models::{
    BankJawaban, DokumenPengetahuan, FungsiAi, Grup, KoneksiKirim, LogError, Nomor, Percakapan, Persona, ProviderAi,
    SumberData, TemplatePesan, Usaha, User,
};

const PENANDA: &str = "RAHASIA-BETA-XYZ";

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

/// Data lengkap milik tenant B, semua bermuatan PENANDA.
struct DataB {
    bank: BankJawaban,
    template: TemplatePesan,
    dokumen: DokumenPengetahuan,
    nomor: Nomor,
    koneksi: KoneksiKirim,
    percakapan: Percakapan,
    grup: Grup,
    log: LogError,
    provider: ProviderAi,
    sumber: SumberData,
}

async fn isi_b(b: &Usaha) -> DataB {
    let koneksi = create!(KoneksiKirim {
        nomor: "6281100000002",
        usaha_id: Some(b.id),
        api_key: "kunci-rahasia-beta-9999",
        webhook_secret: "secret-beta",
        cakupan: "[]",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let nomor = Nomor::dari_koneksi(&koneksi).await.unwrap();
    let bank = create!(BankJawaban {
        usaha_id: b.id,
        pemicu: PENANDA,
        jawaban: "jawaban beta",
        aktif: true,
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let template = create!(TemplatePesan {
        usaha_id: b.id,
        nama: PENANDA,
        bahasa: "id",
        isi: "Halo {{1}}",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let dokumen = create!(DokumenPengetahuan {
        usaha_id: b.id,
        nama: PENANDA,
        nama_file: "beta.txt",
        tipe: "txt",
        hash_isi: "hash-beta",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let percakapan = create!(Percakapan {
        nomor_id: nomor.id,
        usaha_id: Some(b.id),
        kontak: "628555000111",
        nama_kontak: Some(PENANDA),
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let grup = create!(Grup {
        nomor_id: nomor.id,
        usaha_id: Some(b.id),
        jid: "120363000@g.us",
        nama: PENANDA,
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let log = create!(LogError {
        level: "error",
        sumber: "ai",
        pesan: PENANDA,
        usaha_id: Some(b.id),
        sudah_dibaca: false,
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let provider = create!(ProviderAi {
        nama: PENANDA,
        usaha_id: Some(b.id),
        metode_auth: "api_key",
        base_url: Some("https://ai.beta.id/v1"),
        api_key: Some("sk-beta-rahasia-1234567890"),
        status_koneksi: "terhubung",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let sumber = create!(SumberData {
        usaha_id: b.id,
        nama: PENANDA,
        jenis: "json",
        url: "https://data.beta.id/x.json",
        token: Some("token-sumber-beta"),
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    create!(Persona {
        usaha_id: b.id,
        nama: PENANDA,
        karakter: "ramah",
        gaya_bahasa: "santai",
    })
    .await
    .unwrap();
    DataB { bank, template, dokumen, nomor, koneksi, percakapan, grup, log, provider, sumber }
}

macro_rules! teks {
    ($r:expr) => {
        $r.json().to_string()
    };
}

#[laravel::test]
async fn daftar_tidak_membocorkan_data_tenant_lain(app: Application) {
    let (a, _ua) = tenant(&app, "Alfa").await;
    let (b, ub) = tenant(&app, "Beta").await;
    let _ = isi_b(&ub).await;

    for path in [
        "/api/bank",
        "/api/template",
        "/api/dokumen",
        "/api/percakapan",
        "/api/nomor",
        "/api/grup",
        "/api/log-error",
        "/api/provider-ai",
        "/api/kirim",
        "/api/sumber-data",
        "/api/ringkasan",
        "/api/log-autoreply",
        "/api/serah-terima",
        "/api/report",
    ] {
        let r = app.get(path).acting_as(&a).await;
        r.assert_ok();
        let isi = teks!(r);
        assert!(!isi.contains(PENANDA), "{path} membocorkan data tenant lain: {isi}");
        assert!(!isi.contains("sk-beta"), "{path} membocorkan kunci: {isi}");
        assert!(!isi.contains("kunci-rahasia-beta"), "{path} membocorkan kunci: {isi}");
        assert!(!isi.contains("6281100000002"), "{path} membocorkan nomor tenant lain: {isi}");
    }
    // Kontrol: pemilik sah MELIHAT datanya (tes tidak kosong-vakum).
    for path in ["/api/bank", "/api/template", "/api/dokumen", "/api/percakapan", "/api/grup", "/api/log-error"] {
        let r = app.get(path).acting_as(&b).await;
        r.assert_ok();
        assert!(teks!(r).contains(PENANDA), "{path} harus menampilkan data B untuk B");
    }
}

#[laravel::test]
async fn filter_usaha_id_tebakan_tidak_menembus(app: Application) {
    let (a, _ua) = tenant(&app, "Alfa").await;
    let (_b, ub) = tenant(&app, "Beta").await;
    let _ = isi_b(&ub).await;
    for path in ["/api/bank", "/api/template", "/api/dokumen", "/api/percakapan", "/api/nomor", "/api/log-error"] {
        let r = app.get(&format!("{path}?usaha_id={}", ub.id)).acting_as(&a).await;
        assert!(!teks!(r).contains(PENANDA), "{path}?usaha_id= membocorkan data");
    }
}

#[laravel::test]
async fn objek_tenant_lain_404_dan_tidak_berubah(app: Application) {
    let (a, ua) = tenant(&app, "Alfa").await;
    let (_b, ub) = tenant(&app, "Beta").await;
    let d = isi_b(&ub).await;

    // Baca/ubah/hapus lewat ID tebakan → 404, bukan 403.
    app.patch(&format!("/api/bank/{}", d.bank.id))
        .acting_as(&a)
        .json(json!({ "jawaban": "dibajak" }))
        .await
        .assert_status(404);
    app.delete(&format!("/api/bank/{}", d.bank.id)).acting_as(&a).await.assert_status(404);
    app.patch(&format!("/api/template/{}", d.template.id))
        .acting_as(&a)
        .json(json!({ "isi": "dibajak" }))
        .await
        .assert_status(404);
    app.delete(&format!("/api/template/{}", d.template.id)).acting_as(&a).await.assert_status(404);
    app.get(&format!("/api/dokumen/{}", d.dokumen.id)).acting_as(&a).await.assert_status(404);
    app.get(&format!("/api/dokumen/{}/potongan", d.dokumen.id)).acting_as(&a).await.assert_status(404);
    app.patch(&format!("/api/dokumen/{}", d.dokumen.id))
        .acting_as(&a)
        .json(json!({ "nama": "dibajak" }))
        .await
        .assert_status(404);
    app.post(&format!("/api/dokumen/{}/proses-ulang", d.dokumen.id)).acting_as(&a).await.assert_status(404);
    app.post(&format!("/api/dokumen/{}/ekstrak-sumber", d.dokumen.id))
        .acting_as(&a)
        .json(json!({}))
        .await
        .assert_status(404);
    app.delete(&format!("/api/dokumen/{}", d.dokumen.id)).acting_as(&a).await.assert_status(404);
    app.get(&format!("/api/percakapan/{}", d.percakapan.id)).acting_as(&a).await.assert_status(404);
    app.post(&format!("/api/percakapan/{}/balas", d.percakapan.id))
        .acting_as(&a)
        .json(json!({ "isi": "halo dari penyusup" }))
        .await
        .assert_status(404);
    app.post(&format!("/api/percakapan/{}/balas-template", d.percakapan.id))
        .acting_as(&a)
        .json(json!({ "template_id": d.template.id, "parameter": [] }))
        .await
        .assert_status(404);
    app.patch(&format!("/api/nomor/{}", d.nomor.id))
        .acting_as(&a)
        .json(json!({ "label": "dibajak", "aktif": false }))
        .await
        .assert_status(404);
    app.patch(&format!("/api/grup/{}", d.grup.id))
        .acting_as(&a)
        .json(json!({ "aktif": false }))
        .await
        .assert_status(404);
    app.get(&format!("/api/grup/{}/pesan", d.grup.id)).acting_as(&a).await.assert_status(404);
    app.patch(&format!("/api/kirim/{}", d.koneksi.id))
        .acting_as(&a)
        .json(json!({ "webhook_secret": "rahasia-penyusup-123456" }))
        .await
        .assert_status(404);
    let k = KoneksiKirim::find(d.koneksi.id).await.unwrap().unwrap();
    assert_eq!(&*k.webhook_secret, "secret-beta", "rahasia webhook tenant lain berubah");
    app.delete(&format!("/api/kirim/{}", d.koneksi.id)).acting_as(&a).await.assert_status(404);
    app.get(&format!("/api/log-error/{}", d.log.id)).acting_as(&a).await.assert_status(404);
    app.delete(&format!("/api/log-error/{}", d.log.id)).acting_as(&a).await.assert_status(404);
    app.get(&format!("/api/provider-ai/{}", d.provider.id)).acting_as(&a).await.assert_status(404);
    app.patch(&format!("/api/provider-ai/{}", d.provider.id))
        .acting_as(&a)
        .json(json!({ "api_key": "kunci-penyusup" }))
        .await
        .assert_status(404);
    app.post(&format!("/api/provider-ai/{}/tes", d.provider.id))
        .acting_as(&a)
        .json(json!({ "model": "m" }))
        .await
        .assert_status(404);
    app.delete(&format!("/api/provider-ai/{}", d.provider.id)).acting_as(&a).await.assert_status(404);
    app.patch(&format!("/api/sumber-data/{}", d.sumber.id))
        .acting_as(&a)
        .json(json!({ "aktif": false }))
        .await
        .assert_status(404);
    app.delete(&format!("/api/sumber-data/{}", d.sumber.id)).acting_as(&a).await.assert_status(404);
    app.get(&format!("/api/persona/{}", ub.id)).acting_as(&a).await.assert_status(404);
    app.put(&format!("/api/persona/{}", ub.id))
        .acting_as(&a)
        .json(json!({ "nama": "dibajak" }))
        .await
        .assert_status(404);
    app.delete(&format!("/api/persona/{}", ub.id)).acting_as(&a).await.assert_status(404);
    app.patch(&format!("/api/usaha/{}", ub.id))
        .acting_as(&a)
        .json(json!({ "nama": "dibajak" }))
        .await
        .assert_status(404);
    app.delete(&format!("/api/usaha/{}", ub.id)).acting_as(&a).await.assert_status(404);

    // Menulis KE tenant lain lewat usaha_id tebakan juga ditolak.
    app.post("/api/bank")
        .acting_as(&a)
        .json(json!({ "usaha_id": ub.id, "pemicu": "x", "jawaban": "y" }))
        .await
        .assert_status(404);
    app.post("/api/template")
        .acting_as(&a)
        .json(json!({ "usaha_id": ub.id, "nama": "x", "isi": "y" }))
        .await
        .assert_status(404);
    app.get(&format!("/api/usaha/{}/pemakaian", ub.id)).acting_as(&a).await.assert_status(404);
    app.get(&format!("/api/usaha/{}/ekspor", ub.id)).acting_as(&a).await.assert_status(404);
    app.get(&format!("/api/usaha/{}/audit", ub.id)).acting_as(&a).await.assert_status(404);
    app.get(&format!("/api/usaha/{}/anggota", ub.id)).acting_as(&a).await.assert_status(404);
    app.post(&format!("/api/usaha/{}/undangan", ub.id))
        .acting_as(&a)
        .json(json!({ "email": "x@contoh.id" }))
        .await
        .assert_status(404);

    // Tidak ada yang berubah di database.
    assert_eq!(BankJawaban::find(d.bank.id).await.unwrap().unwrap().jawaban, "jawaban beta");
    assert_eq!(TemplatePesan::find(d.template.id).await.unwrap().unwrap().isi, "Halo {{1}}");
    assert_eq!(DokumenPengetahuan::find(d.dokumen.id).await.unwrap().unwrap().nama, PENANDA);
    assert!(KoneksiKirim::find(d.koneksi.id).await.unwrap().is_some());
    assert!(LogError::find(d.log.id).await.unwrap().is_some());
    let n = Nomor::find(d.nomor.id).await.unwrap().unwrap();
    assert!(n.aktif == d.nomor.aktif && n.label == d.nomor.label && n.label.as_deref() != Some("dibajak"));
    assert!(Grup::find(d.grup.id).await.unwrap().unwrap().aktif);
    let p = ProviderAi::find(d.provider.id).await.unwrap().unwrap();
    assert_eq!(p.api_key.as_ref().map(|k| k.as_str()), Some("sk-beta-rahasia-1234567890"));
    assert!(Persona::untuk_usaha(ub.id).await.unwrap().is_some());
    assert!(Usaha::find(ub.id).await.unwrap().unwrap().aktif);
    assert_eq!(Usaha::find(ua.id).await.unwrap().unwrap().nama, "Alfa");
}

#[laravel::test]
async fn rahasia_tidak_tampil_penuh_di_respons_pemilik(app: Application) {
    let (b, ub) = tenant(&app, "Beta").await;
    let d = isi_b(&ub).await;
    let r = app.get("/api/provider-ai").acting_as(&b).await;
    r.assert_ok();
    let isi = teks!(r);
    assert!(isi.contains(PENANDA));
    assert!(!isi.contains("sk-beta-rahasia-1234567890"), "kunci API utuh bocor: {isi}");
    let r = app.get(&format!("/api/provider-ai/{}", d.provider.id)).acting_as(&b).await;
    assert!(!teks!(r).contains("sk-beta-rahasia-1234567890"));
    let r = app.get("/api/kirim").acting_as(&b).await;
    assert!(!teks!(r).contains("kunci-rahasia-beta-9999"), "api key koneksi utuh bocor");
    assert!(!teks!(r).contains("secret-beta"), "webhook secret bocor");
    let r = app.get("/api/sumber-data").acting_as(&b).await;
    assert!(!teks!(r).contains("token-sumber-beta"), "token sumber data bocor");
}

#[laravel::test]
async fn tenant_tidak_bisa_memakai_provider_atau_nomor_tenant_lain(app: Application) {
    let (a, ua) = tenant(&app, "Alfa").await;
    let (_b, ub) = tenant(&app, "Beta").await;
    let d = isi_b(&ub).await;

    // Pemetaan fungsi AI ke provider B → ditolak, tidak tersimpan.
    app.put("/api/fungsi-ai")
        .acting_as(&a)
        .json(json!({ "fungsi": "balas", "provider_ai_id": d.provider.id, "model": "m", "usaha_id": ua.id }))
        .await
        .assert_status(422);
    assert!(FungsiAi::untuk("balas", Some(ua.id)).await.unwrap().is_none());
    // Mengubah pemetaan fungsi milik B → 404.
    app.put("/api/fungsi-ai")
        .acting_as(&a)
        .json(json!({ "fungsi": "balas", "model": "m", "usaha_id": ub.id }))
        .await
        .assert_status(404);
    app.get(&format!("/api/fungsi-ai?usaha_id={}", ub.id)).acting_as(&a).await.assert_status(404);

    // Provider tenant B tidak bisa dipinjam lewat resolusi runtime.
    assert!(ProviderAi::untuk_usaha(d.provider.id, Some(ua.id)).await.unwrap().is_none());
    assert!(ProviderAi::untuk_usaha(d.provider.id, Some(ub.id)).await.unwrap().is_some());

    // Mengambil alih nomor B lewat endpoint unofficial / tempel usaha.
    let mut nomor_uno = create!(Nomor {
        nomor: "6281100000003",
        jalur: "unofficial",
        status: "connected",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    nomor_uno.tetapkan_usaha(&[ub.id], Some(ub.id)).await.unwrap();
    app.post("/api/nomor/unofficial")
        .acting_as(&a)
        .json(json!({ "nomor": "6281100000003", "usaha_id": ua.id, "setuju_risiko_unofficial": true }))
        .await
        .assert_status(422);
    app.post("/api/nomor/unofficial/6281100000003/putus").acting_as(&a).await.assert_status(404);
    app.delete("/api/nomor/unofficial/6281100000003").acting_as(&a).await.assert_status(404);
    app.get("/api/nomor/unofficial/6281100000003/status").acting_as(&a).await.assert_status(404);
    // Tanpa persetujuan risiko, tenant tidak boleh memulai jalur unofficial.
    app.post("/api/nomor/unofficial")
        .acting_as(&a)
        .json(json!({ "nomor": "6281100000009", "usaha_id": ua.id }))
        .await
        .assert_status(422);
    app.patch(&format!("/api/nomor/{}", d.nomor.id))
        .acting_as(&a)
        .json(json!({ "usaha_id": ua.id }))
        .await
        .assert_status(404);
    let n = Nomor::find(d.nomor.id).await.unwrap().unwrap();
    assert_eq!(n.usaha_id, Some(ub.id));

    // Menimpa koneksi Kirim B dengan nomor yang sama.
    let _http = client::fake().with(
        "api.kirim.ozolab.id/v1/me",
        client::response().json(json!({
            "success": true,
            "data": { "phone": { "display_phone_number": "+62 811-0000-0002" }, "scopes": ["messages:send"] }
        })),
    );
    app.post("/api/kirim")
        .acting_as(&a)
        .json(json!({ "api_key": "kunci-penyusup", "usaha_id": ua.id }))
        .await
        .assert_status(422);
    let k = KoneksiKirim::find(d.koneksi.id).await.unwrap().unwrap();
    assert_eq!(k.api_key.as_str(), "kunci-rahasia-beta-9999");
}

#[laravel::test]
async fn token_mcp_hanya_untuk_superadmin_platform(app: Application) {
    let (a, _ua) = tenant(&app, "Alfa").await;
    let platform = User::factory().superadmin().create().await.unwrap();
    // Tenant biasa tidak bisa membuat token MCP (MCP belum per tenant).
    app.post("/api/mcp/token")
        .acting_as(&a)
        .json(json!({ "nama": "x", "cakupan": "baca" }))
        .await
        .assert_status(404);
    // Token platform tidak terlihat oleh tenant.
    app.post("/api/mcp/token")
        .acting_as(&platform)
        .json(json!({ "nama": "milik-platform", "cakupan": "baca" }))
        .await
        .assert_created();
    let r = app.get("/api/mcp/token").acting_as(&a).await;
    r.assert_ok();
    assert!(!teks!(r).contains("milik-platform"));
    // Klien OAuth MCP: tenant tidak boleh melihat/mencabut.
    app.get("/api/oauth/klien").acting_as(&a).await.assert_status(404);
}

#[laravel::test]
async fn panel_platform_tertutup_bagi_tenant(app: Application) {
    let (a, ua) = tenant(&app, "Alfa").await;
    for path in ["/api/platform/tenant", "/api/platform/paket", "/api/platform/audit"] {
        app.get(path).acting_as(&a).await.assert_status(404);
    }
    app.patch(&format!("/api/platform/tenant/{}", ua.id))
        .acting_as(&a)
        .json(json!({ "perpanjang_langganan_hari": 3650 }))
        .await
        .assert_status(404);
    // Pengaturan platform: tenant tidak boleh mengubah, nomor pemilik tidak tampil.
    app.patch("/api/pengaturan")
        .acting_as(&a)
        .json(json!({ "mode_usaha": "satu" }))
        .await
        .assert_status(404);
    let r = app.get("/api/pengaturan").acting_as(&a).await;
    r.assert_ok();
    let v: Value = r.json();
    assert!(v["data"]["nomor_pemilik"].is_null());
}
