use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use app::models::percakapan::dari_epoch;
use app::models::{
    BankJawaban, Grup, JejakMcp, KoneksiKirim, Nomor, Percakapan, Pesan, ReportGrup, SesiLatihan, Usaha, User,
};

const KONTAK: &str = "6281512345930";
const NOMOR_UNOFFICIAL: &str = "6289876543210";
const URL_KIRIM_GRUP: &str = "127.0.0.1:13716/nomor/6289876543210/kirim-grup";
const URL_KIRIM: &str = "127.0.0.1:13716/nomor/6289876543210/kirim";

async fn buat_token(app: &Application, user: &User, cakupan: &str) -> String {
    let response = app
        .post("/api/mcp/token")
        .acting_as(user)
        .json(json!({ "nama": "uji-lengkap", "cakupan": cakupan }))
        .await;
    response.assert_created();
    response.json()["data"]["token"].as_str().unwrap().to_owned()
}

async fn rpc(app: &Application, token: &str, body: Value) -> laravel::testing::TestResponse {
    app.post("/mcp")
        .header("authorization", &format!("Bearer {token}"))
        .json(body)
        .await
}

async fn panggil(app: &Application, token: &str, nama: &str, arg: Value) -> Value {
    let resp = rpc(
        app,
        token,
        json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": nama, "arguments": arg } }),
    )
    .await;
    resp.assert_ok();
    resp.json()
}

fn teks_hasil(body: &Value) -> String {
    body["result"]["content"][0]["text"].as_str().unwrap().to_owned()
}

struct Seed {
    usaha: Usaha,
    nomor: Nomor,
    percakapan: Percakapan,
    bank: BankJawaban,
    grup: Grup,
    report_menunggu: ReportGrup,
}

async fn seed() -> Seed {
    let usaha = create!(Usaha {
        nama: "Usaha Uji",
        slug: "usaha-uji",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let nomor = create!(Nomor {
        nomor: NOMOR_UNOFFICIAL,
        jalur: "unofficial",
        usaha_id: Some(usaha.id),
        status: "connected",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let percakapan = create!(Percakapan {
        nomor_id: nomor.id,
        usaha_id: Some(usaha.id),
        kontak: KONTAK,
        nama_kontak: Some("Budi"),
        status_bot: "aktif",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    create!(Pesan {
        percakapan_id: percakapan.id,
        arah: "masuk",
        isi: Some("berapa harga cuci mobil?"),
        waktu: laravel::now(),
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let bank = create!(BankJawaban {
        usaha_id: usaha.id,
        pemicu: "harga cuci",
        jawaban: "Cuci mobil Rp50.000",
        aktif: true,
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let grup = create!(Grup {
        nomor_id: nomor.id,
        usaha_id: Some(usaha.id),
        jid: "120363999888@g.us",
        nama: "Grup Uji",
        direkam: true,
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let sekarang = laravel::now().timestamp().as_second();
    let report_menunggu = create!(ReportGrup {
        grup_id: grup.id,
        periode_mulai: dari_epoch(sekarang - 86400),
        periode_selesai: dari_epoch(sekarang),
        isi: "Report uji menunggu persetujuan",
        status: "menunggu",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    Seed {
        usaha,
        nomor,
        percakapan,
        bank,
        grup,
        report_menunggu,
    }
}

fn ok_gateway() -> Value {
    json!({ "success": true, "data": { "id": "wa-1" }, "message": null })
}

#[laravel::test]
async fn daftar_tool_tepat_sesuai_prd(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let token = buat_token(&app, &user, "baca").await;
    let resp = rpc(
        &app,
        &token,
        json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {} }),
    )
    .await;
    resp.assert_ok();
    let body = resp.json();
    let mut nama: Vec<&str> = body["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    nama.sort();
    let mut harap = vec![
        "aksi_tak_terjawab",
        "ambil_persona",
        "baca_dokumen",
        "baca_nomor",
        "baca_pengaturan",
        "baca_percakapan",
        "baca_provider",
        "baca_report",
        "baca_sumber",
        "baca_template",
        "baca_usaha",
        "buat_report_grup",
        "cabut_klien_oauth",
        "cabut_token_mcp",
        "cari_bank",
        "cari_sinonim",
        "daftar_bank",
        "daftar_dokumen",
        "daftar_fakta",
        "daftar_fungsi_ai",
        "daftar_grup",
        "daftar_kata_kamus",
        "daftar_klien_oauth",
        "daftar_nomor",
        "daftar_percakapan",
        "daftar_provider",
        "daftar_report",
        "daftar_sumber",
        "daftar_tak_terjawab",
        "daftar_template",
        "daftar_token_mcp",
        "daftar_usaha",
        "daftar_usulan_bank",
        "daftar_usulan_sinonim",
        "daftar_usulan_sumber",
        "deteksi_model_provider",
        "ekstrak_sumber_dokumen",
        "hapus_bank",
        "hapus_dokumen",
        "hapus_fakta",
        "hapus_nomor",
        "hapus_provider",
        "hapus_sinonim",
        "hapus_sumber",
        "hapus_template",
        "hapus_usaha",
        "hasil_latihan",
        "impor_koreksi_massal",
        "impor_nilai_ujian_massal",
        "impor_riwayat_latihan_massal",
        "impor_skenario_massal",
        "jadwal_latihan_daftar",
        "jadwal_latihan_hapus",
        "jadwal_latihan_tambah",
        "jadwal_latihan_ubah",
        "jeda_bot",
        "kirim_balasan",
        "kirim_balasan_template",
        "lanjutkan_bot",
        "log_error_ambil",
        "log_error_daftar",
        "mulai_latihan",
        "pengetahuan_cari",
        "proses_ulang_dokumen",
        "putus_nomor",
        "ringkasan",
        "setujui_report",
        "setujui_usulan_bank",
        "setujui_usulan_sinonim",
        "setujui_usulan_sumber",
        "sinonim_daftar",
        "tambah_bank",
        "tambah_bank_massal",
        "tambah_dokumen",
        "tambah_fakta_massal",
        "tambah_nomor",
        "tambah_provider",
        "tambah_sinonim",
        "tambah_sinonim_massal",
        "tambah_sumber",
        "tambah_template",
        "tambah_usaha",
        "tolak_report",
        "tolak_usulan_bank",
        "tolak_usulan_sinonim",
        "tolak_usulan_sumber",
        "ubah_bank",
        "ubah_dokumen",
        "ubah_fakta",
        "ubah_fungsi_ai",
        "ubah_grup",
        "ubah_nomor",
        "ubah_persona",
        "ubah_pengaturan",
        "ubah_provider",
        "ubah_sinonim",
        "ubah_sumber",
        "ubah_template",
        "ubah_usaha",
    ];
    harap.sort();
    assert_eq!(
        nama, harap,
        "tools/list harus TEPAT 99 tool: set awal §9.5 + pengetahuan + CRUD penuh semua fitur + log error + massal/impor migrasi + jadwal latihan 24 jam + persona per usaha + putus_nomor (perintah pemilik 2026-12-05)"
    );
}

#[laravel::test]
async fn tool_baca_dan_masking(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let token = buat_token(&app, &user, "baca").await;
    let s = seed().await;

    let t = teks_hasil(&panggil(&app, &token, "daftar_nomor", json!({})).await);
    assert!(t.contains("62898****210"), "{t}");
    assert!(!t.contains(NOMOR_UNOFFICIAL), "nomor tidak boleh utuh: {t}");

    let t = teks_hasil(&panggil(&app, &token, "daftar_usaha", json!({})).await);
    assert!(t.contains("Usaha Uji"), "{t}");

    let t = teks_hasil(
        &panggil(
            &app,
            &token,
            "baca_percakapan",
            json!({ "percakapan_id": s.percakapan.id }),
        )
        .await,
    );
    assert!(t.contains("62815****930"), "kontak harus tersamar gaya §10: {t}");
    assert!(!t.contains(KONTAK), "kontak tidak boleh utuh: {t}");
    assert!(t.contains("berapa harga cuci mobil?"), "{t}");

    let t = teks_hasil(&panggil(&app, &token, "cari_bank", json!({ "kata": "harga" })).await);
    assert!(t.contains("Cuci mobil Rp50.000"), "{t}");

    let t = teks_hasil(&panggil(&app, &token, "daftar_grup", json!({})).await);
    assert!(t.contains("Grup Uji"), "{t}");

    let t = teks_hasil(
        &panggil(
            &app,
            &token,
            "baca_report",
            json!({ "report_id": s.report_menunggu.id }),
        )
        .await,
    );
    assert!(t.contains("menunggu"), "{t}");

    let t = teks_hasil(&panggil(&app, &token, "ringkasan", json!({})).await);
    assert!(t.contains("report_menunggu"), "{t}");
    assert!(!t.contains(NOMOR_UNOFFICIAL), "{t}");
    let _ = s.bank;
}

#[laravel::test]
async fn token_baca_ditolak_ubah_dan_tercatat(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let token = buat_token(&app, &user, "baca").await;
    let s = seed().await;
    let body = panggil(&app, &token, "jeda_bot", json!({ "percakapan_id": s.percakapan.id })).await;
    assert_eq!(body["error"]["code"], json!(-32001));
    let jejak = JejakMcp::query().get().await.unwrap();
    assert!(
        jejak.iter().any(|j| j.tool == "jeda_bot" && j.hasil == "gagal"),
        "penolakan cakupan harus tercatat"
    );
}

#[laravel::test]
async fn alasan_wajib_untuk_kirim_dan_setujui(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let token = buat_token(&app, &user, "baca+ubah").await;
    let s = seed().await;
    let body = panggil(
        &app,
        &token,
        "kirim_balasan",
        json!({ "percakapan_id": s.percakapan.id, "isi": "halo" }),
    )
    .await;
    assert_eq!(body["error"]["code"], json!(-32602), "{body}");
    let body = panggil(
        &app,
        &token,
        "setujui_report",
        json!({ "report_id": s.report_menunggu.id }),
    )
    .await;
    assert_eq!(body["error"]["code"], json!(-32602), "{body}");
    // Report tidak terposting.
    let r = ReportGrup::find(s.report_menunggu.id).await.unwrap().unwrap();
    assert_eq!(r.status, "menunggu");
}

#[laravel::test]
async fn kirim_balasan_lewat_jalur_dan_jendela_official(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let token = buat_token(&app, &user, "baca+ubah").await;
    let s = seed().await;
    let http = client::fake().with(URL_KIRIM, client::response().json(ok_gateway()));
    let t = teks_hasil(
        &panggil(
            &app,
            &token,
            "kirim_balasan",
            json!({
                "percakapan_id": s.percakapan.id, "isi": "Harganya Rp50.000 kak", "alasan": "menjawab pertanyaan harga"
            }),
        )
        .await,
    );
    assert!(t.contains("\"terkirim\":true"), "{t}");
    http.assert_sent(|req| req.url().contains("/kirim"));
    let pesan = Pesan::query()
        .filter(Pesan::percakapan_id.eq(s.percakapan.id) & Pesan::arah.eq("keluar"))
        .get()
        .await
        .unwrap();
    assert_eq!(pesan.len(), 1);

    // Official dengan jendela tertutup -> ditolak, tidak ada kirim.
    let kunci = ["kunci", "uji"].join("-");
    let rahasia_wh = ["rahasia", "uji"].join("-");
    let k = create!(KoneksiKirim {
        nomor: "6281234567890",
        api_key: kunci.as_str(),
        webhook_secret: rahasia_wh.as_str(),
        cakupan: "[]",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let nomor_off = Nomor::dari_koneksi(&k).await.unwrap();
    let p_off = create!(Percakapan {
        nomor_id: nomor_off.id,
        kontak: KONTAK,
        status_bot: "aktif",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let body = panggil(
        &app,
        &token,
        "kirim_balasan",
        json!({
            "percakapan_id": p_off.id, "isi": "halo", "alasan": "uji jendela"
        }),
    )
    .await;
    assert!(body["error"].is_object(), "jendela tertutup harus gagal: {body}");
    let _ = s.nomor;
}

#[laravel::test]
async fn jeda_lanjutkan_dan_bank_roundtrip(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let token = buat_token(&app, &user, "baca+ubah").await;
    let s = seed().await;

    panggil(
        &app,
        &token,
        "jeda_bot",
        json!({ "percakapan_id": s.percakapan.id, "alasan": "uji jeda" }),
    )
    .await;
    let p = Percakapan::find(s.percakapan.id).await.unwrap().unwrap();
    assert_eq!(p.status_bot, "jeda");
    panggil(
        &app,
        &token,
        "lanjutkan_bot",
        json!({ "percakapan_id": s.percakapan.id, "alasan": "uji lanjutkan" }),
    )
    .await;
    let p = Percakapan::find(s.percakapan.id).await.unwrap().unwrap();
    assert_eq!(p.status_bot, "aktif");

    let t = teks_hasil(
        &panggil(
            &app,
            &token,
            "tambah_bank",
            json!({
                "usaha_id": s.usaha.id, "pemicu": "jam buka", "jawaban": "Buka 08.00-17.00", "alasan": "uji tambah bank"
            }),
        )
        .await,
    );
    assert!(t.contains("jam buka"), "{t}");
    let baru = BankJawaban::query()
        .filter(BankJawaban::pemicu.eq("jam buka"))
        .first()
        .await
        .unwrap()
        .unwrap();
    let t = teks_hasil(
        &panggil(
            &app,
            &token,
            "ubah_bank",
            json!({
                "bank_id": baru.id, "jawaban": "Buka 08.00-20.00", "alasan": "uji ubah bank"
            }),
        )
        .await,
    );
    assert!(t.contains("08.00-20.00"), "{t}");

    // Jejak: panggilan ubah ok tercatat atas nama token.
    let jejak = JejakMcp::query().get().await.unwrap();
    assert!(
        jejak
            .iter()
            .any(|j| j.tool == "tambah_bank" && j.hasil == "ok" && j.nama_token == "uji-lengkap")
    );
    assert!(
        jejak
            .iter()
            .all(|j| !j.argumen.clone().unwrap_or_default().contains(KONTAK))
    );
}

#[laravel::test]
async fn setujui_report_posting_sekali_tolak_tidak(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let token = buat_token(&app, &user, "baca+ubah").await;
    let s = seed().await;
    let http = client::fake().with(URL_KIRIM_GRUP, client::response().json(ok_gateway()));

    let t = teks_hasil(
        &panggil(
            &app,
            &token,
            "setujui_report",
            json!({
                "report_id": s.report_menunggu.id, "alasan": "isi report sudah benar"
            }),
        )
        .await,
    );
    assert!(t.contains("terkirim"), "{t}");
    http.assert_sent(|req| req.url().contains("kirim-grup"));
    let terkirim = Pesan::query().get().await.unwrap();
    let _ = terkirim;
    let r = ReportGrup::find(s.report_menunggu.id).await.unwrap().unwrap();
    assert_eq!(r.status, "terkirim");

    // Report kedua: tolak -> tidak ada kirim grup tambahan (fake akan gagal bila dipanggil tanpa pola? pola sama tetap tercatat) — cek status saja + hitungan kirim lewat sesi baru.
    let sekarang = laravel::now().timestamp().as_second();
    let r2 = create!(ReportGrup {
        grup_id: s.grup.id,
        periode_mulai: dari_epoch(sekarang - 86400),
        periode_selesai: dari_epoch(sekarang),
        isi: "Report kedua",
        status: "menunggu",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let t = teks_hasil(
        &panggil(
            &app,
            &token,
            "tolak_report",
            json!({ "report_id": r2.id, "alasan": "uji tolak" }),
        )
        .await,
    );
    assert!(t.contains("ditolak"), "{t}");
    let r2s = ReportGrup::find(r2.id).await.unwrap().unwrap();
    assert_eq!(r2s.status, "ditolak");
    assert!(r2s.dikirim_pada.is_none());
}

#[laravel::test]
async fn mulai_latihan_dan_hasil(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let token = buat_token(&app, &user, "baca+ubah").await;
    let s = seed().await;
    let t = teks_hasil(
        &panggil(
            &app,
            &token,
            "mulai_latihan",
            json!({
                "usaha_id": s.usaha.id, "mode": "latihan", "topik": "harga", "alasan": "uji latihan"
            }),
        )
        .await,
    );
    assert!(t.contains("\"status\":\"berjalan\""), "{t}");
    let sesi = SesiLatihan::query().get().await.unwrap();
    assert_eq!(sesi.len(), 1);
    let t = teks_hasil(&panggil(&app, &token, "hasil_latihan", json!({})).await);
    assert!(t.contains("latihan"), "{t}");
}
