use laravel::http::client;
use laravel::http::client::Attachment;
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use app::models::{FaktaSumberData, FungsiAi, ProviderAi, Usaha, User, UsulanSumberData};

const ISI_RUNDOWN: &str = "Rundown Kopdar Komunitas\n\nAcara kopdar pertama pengurus digelar pada Sabtu, 5 Desember 2026 di Arrah Pulang Coffee, Berkoh. Acara dimulai pukul 16.00 WIB sampai selesai. Kuota peserta kopdar adalah 20 orang. Pendaftaran dibuka untuk anggota komunitas yang sudah terdaftar di situs resmi komunitas Purwokerto.";

const ISI_RUNDOWN_BARU: &str = "Rundown Kopdar Komunitas Edisi Berikutnya\n\nAcara kopdar berikutnya digelar pada Sabtu, 12 Desember 2026 di tempat yang akan diumumkan kemudian. Acara dimulai pukul 19.00 WIB sampai selesai. Pendaftaran dibuka untuk seluruh anggota komunitas yang sudah terdaftar di situs resmi komunitas Purwokerto dan sekitarnya.";

fn chat(teks: &str) -> Value {
    json!({ "choices": [{ "message": { "role": "assistant", "content": teks } }] })
}

/// Balasan AI ekstrak: satu entri valid, satu entri kutipan karangan,
/// satu duplikat kunci (harus ter-dedupe).
const BALASAN_AI: &str = r#"[
  {"kunci": "kuota_peserta", "label": "Kuota Peserta", "nilai": "20 orang", "kutipan_sumber": "Kuota peserta kopdar adalah 20 orang."},
  {"kunci": "lokasi_kopdar", "label": "Lokasi Kopdar", "nilai": "Arrah Pulang Coffee, Berkoh", "kutipan_sumber": "Acara kopdar pertama pengurus digelar pada Sabtu, 5 Desember 2026 di Arrah Pulang Coffee, Berkoh."},
  {"kunci": "hadiah_utama", "label": "Hadiah Utama", "nilai": "satu unit laptop", "kutipan_sumber": "Hadiah utama berupa satu unit laptop gaming terbaru."},
  {"kunci": "kuota_peserta", "label": "Kuota Duplikat", "nilai": "99 orang", "kutipan_sumber": "Kuota peserta kopdar adalah 20 orang."}
]"#;

async fn usaha_lain() -> Usaha {
    create!(Usaha {
        nama: "Usaha B",
        slug: "usaha-b",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap()
}

async fn unggah(app: &Application, user: &User, usaha_id: u64, nama_file: &str, isi: &[u8]) -> u64 {
    let resp = app
        .post("/api/dokumen")
        .acting_as(user)
        .form(json!({ "usaha_id": usaha_id }))
        .attach("berkas", Attachment::from_data(isi.to_vec(), nama_file))
        .await;
    resp.assert_created();
    resp.json()["data"]["id"].as_u64().unwrap()
}

async fn pasang_ai(ekstrak_json: &str) -> client::HttpFake {
    let kunci_uji = ["kunci", "uji"].join("-");
    let p = create!(ProviderAi {
        nama: "Ekstrak",
        metode_auth: "api_key",
        base_url: Some("https://ekstrak.contoh.id/v1"),
        api_key: Some(kunci_uji.as_str()),
        status_koneksi: "belum",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    create!(FungsiAi {
        fungsi: "ekstrak",
        provider_ai_id: Some(p.id),
        model: Some("model-x"),
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    client::fake().with(
        "ekstrak.contoh.id/v1/chat/completions",
        client::response().json(chat(ekstrak_json)),
    )
}

async fn ekstrak(app: &Application, user: &User, dokumen_id: u64) -> laravel::testing::TestResponse {
    app.post(&format!("/api/dokumen/{dokumen_id}/ekstrak-sumber"))
        .acting_as(user)
        .json(json!({ "fokus": "ambil tanggal, lokasi, jam, dan kuota acara" }))
        .await
}

async fn daftar_usulan(app: &Application, user: &User, usaha_id: u64) -> Vec<Value> {
    let resp = app
        .get(&format!("/api/usulan-sumber-data?usaha_id={usaha_id}&per_halaman=100"))
        .acting_as(user)
        .await;
    resp.assert_ok();
    resp.json()["data"]["items"].as_array().unwrap().clone()
}

#[laravel::test]
async fn ekstrak_mengantrekan_usulan_dan_memvalidasi_kutipan(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let a = Usaha::utama().await.unwrap();
    let _http = pasang_ai(BALASAN_AI).await;
    let dok_id = unggah(&app, &user, a.id, "rundown.txt", ISI_RUNDOWN.as_bytes()).await;

    let resp = ekstrak(&app, &user, dok_id).await;
    // Ekstraksi sekarang pekerjaan antrean: 202 "diproses" (di test
    // antrean sync sehingga usulan langsung terbentuk di bawah).
    resp.assert_status(202);
    assert_eq!(resp.json()["data"]["status"], "diproses");

    let usulan = daftar_usulan(&app, &user, a.id).await;
    assert_eq!(usulan.len(), 3);
    let kuota = usulan.iter().find(|u| u["kunci"] == "kuota_peserta").unwrap();
    assert_eq!(kuota["status"], "menunggu");
    assert_eq!(kuota["kutipan_valid"], true, "kutipan verbatim harus valid: {kuota}");
    assert!(kuota["potongan_id"].as_u64().is_some());
    assert_eq!(kuota["nama_dokumen"], "rundown.txt");
    // Kutipan karangan AI: tetap masuk antrean TETAPI ditandai tidak valid.
    let hadiah = usulan.iter().find(|u| u["kunci"] == "hadiah_utama").unwrap();
    assert_eq!(
        hadiah["kutipan_valid"], false,
        "kutipan karangan harus ditandai: {hadiah}"
    );
    // Belum ada fakta resmi sebelum persetujuan.
    assert_eq!(FaktaSumberData::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn ekstrak_tanpa_fungsi_dan_dokumen_belum_siap_422(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let a = Usaha::utama().await.unwrap();
    let dok_id = unggah(&app, &user, a.id, "rundown.txt", ISI_RUNDOWN.as_bytes()).await;

    // Fungsi ekstrak belum dipasangkan provider → 422 jujur.
    ekstrak(&app, &user, dok_id).await.assert_status(422);

    // Dokumen belum siap → 422 juga (baris dibuat langsung, status antre).
    let _http = pasang_ai(BALASAN_AI).await;
    let dok_antre = create!(app::models::DokumenPengetahuan {
        usaha_id: a.id,
        nama: "antre.txt",
        nama_file: "antre.txt",
        tipe: "txt",
        ukuran: 10,
        hash_isi: "hash-antre",
        status: "antre",
        aktif: true,
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    ekstrak(&app, &user, dok_antre.id).await.assert_status(422);
}

#[laravel::test]
async fn setujui_membuat_fakta_dan_placeholder_render(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let a = Usaha::utama().await.unwrap();
    let _http = pasang_ai(BALASAN_AI).await;
    let dok_id = unggah(&app, &user, a.id, "rundown.txt", ISI_RUNDOWN.as_bytes()).await;
    ekstrak(&app, &user, dok_id).await.assert_status(202);
    let usulan = daftar_usulan(&app, &user, a.id).await;
    let kuota = usulan.iter().find(|u| u["kunci"] == "kuota_peserta").unwrap();
    let uid = kuota["id"].as_u64().unwrap();

    app.post(&format!("/api/usulan-sumber-data/{uid}/setujui"))
        .acting_as(&user)
        .json(json!({}))
        .await
        .assert_created();

    // Fakta resmi ada dengan provenans dokumen + kutipan.
    let fakta = FaktaSumberData::query().get().await.unwrap();
    assert_eq!(fakta.len(), 1);
    assert_eq!(fakta[0].kunci, "kuota_peserta");
    assert_eq!(fakta[0].nilai, "20 orang");
    assert_eq!(fakta[0].dokumen_id, Some(dok_id));
    assert_eq!(
        fakta[0].kutipan_sumber.as_deref(),
        Some("Kuota peserta kopdar adalah 20 orang.")
    );
    assert!(!fakta[0].perlu_ditinjau);

    // Placeholder render lewat mekanisme bank yang sudah ada.
    let hasil = app::bank::render("Kuota peserta: {{kuota_peserta}} orang ya", a.id)
        .await
        .expect("placeholder harus teratasi dari fakta dokumen");
    assert_eq!(hasil, "Kuota peserta: 20 orang orang ya");

    // Usulan berstatus disetujui.
    let u = UsulanSumberData::find(uid).await.unwrap().unwrap();
    assert_eq!(u.status, "disetujui");
    assert!(u.diputuskan_pada.is_some());
}

#[laravel::test]
async fn konflik_kunci_harus_diputuskan_pemilik(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let a = Usaha::utama().await.unwrap();
    let _http = pasang_ai(BALASAN_AI).await;
    let dok1 = unggah(&app, &user, a.id, "rundown.txt", ISI_RUNDOWN.as_bytes()).await;
    ekstrak(&app, &user, dok1).await.assert_status(202);
    let usulan = daftar_usulan(&app, &user, a.id).await;
    let uid1 = usulan.iter().find(|u| u["kunci"] == "kuota_peserta").unwrap()["id"]
        .as_u64()
        .unwrap();
    app.post(&format!("/api/usulan-sumber-data/{uid1}/setujui"))
        .acting_as(&user)
        .json(json!({}))
        .await
        .assert_created();

    // Ekstrak kedua (dokumen lain, isi sedikit berbeda agar lolos cek
    // duplikat hash) menghasilkan kunci yang sama.
    let isi2 = format!(
        "{ISI_RUNDOWN}\n\nCatatan: rundown dapat berubah sewaktu-waktu mengikuti arahan panitia acara komunitas."
    );
    let dok2 = unggah(&app, &user, a.id, "rundown2.txt", isi2.as_bytes()).await;
    ekstrak(&app, &user, dok2).await.assert_status(202);
    let usulan2 = daftar_usulan(&app, &user, a.id).await;
    let uid2 = usulan2
        .iter()
        .find(|u| u["kunci"] == "kuota_peserta" && u["status"] == "menunggu")
        .unwrap()["id"]
        .as_u64()
        .unwrap();

    // Tanpa keputusan konflik → 409, fakta lama tidak berubah.
    app.post(&format!("/api/usulan-sumber-data/{uid2}/setujui"))
        .acting_as(&user)
        .json(json!({}))
        .await
        .assert_status(409);
    // Keputusan "nama_baru" → fakta kedua dengan kunci baru.
    app.post(&format!("/api/usulan-sumber-data/{uid2}/setujui"))
        .acting_as(&user)
        .json(json!({ "konflik": "nama_baru", "kunci_baru": "kuota_peserta_v2" }))
        .await
        .assert_created();
    let semua = FaktaSumberData::query().get().await.unwrap();
    assert_eq!(semua.len(), 2);
    assert!(semua.iter().any(|f| f.kunci == "kuota_peserta_v2"));

    // Keputusan "ganti": usulan lokasi kedua menimpa fakta lokasi pertama.
    let lok1 = usulan.iter().find(|u| u["kunci"] == "lokasi_kopdar").unwrap()["id"]
        .as_u64()
        .unwrap();
    app.post(&format!("/api/usulan-sumber-data/{lok1}/setujui"))
        .acting_as(&user)
        .json(json!({}))
        .await
        .assert_created();
    let usulan3 = daftar_usulan(&app, &user, a.id).await;
    let lok2 = usulan3
        .iter()
        .find(|u| u["kunci"] == "lokasi_kopdar" && u["status"] == "menunggu")
        .unwrap()["id"]
        .as_u64()
        .unwrap();
    app.post(&format!("/api/usulan-sumber-data/{lok2}/setujui"))
        .acting_as(&user)
        .json(json!({ "konflik": "ganti" }))
        .await
        .assert_created();
    let lokasi: Vec<_> = FaktaSumberData::query()
        .get()
        .await
        .unwrap()
        .into_iter()
        .filter(|f| f.kunci == "lokasi_kopdar")
        .collect();
    assert_eq!(lokasi.len(), 1, "ganti tidak boleh menggandakan fakta");
    assert_eq!(
        lokasi[0].dokumen_id,
        Some(dok2),
        "provenans berpindah ke dokumen terbaru"
    );
}

#[laravel::test]
async fn edit_dan_tolak_usulan(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let a = Usaha::utama().await.unwrap();
    let _http = pasang_ai(BALASAN_AI).await;
    let dok_id = unggah(&app, &user, a.id, "rundown.txt", ISI_RUNDOWN.as_bytes()).await;
    ekstrak(&app, &user, dok_id).await.assert_status(202);
    let usulan = daftar_usulan(&app, &user, a.id).await;
    let uid = usulan.iter().find(|u| u["kunci"] == "kuota_peserta").unwrap()["id"]
        .as_u64()
        .unwrap();

    // Edit nilai sebelum disetujui.
    let resp = app
        .patch(&format!("/api/usulan-sumber-data/{uid}"))
        .acting_as(&user)
        .json(json!({ "nilai": "25 orang" }))
        .await;
    resp.assert_ok();
    assert_eq!(resp.json()["data"]["nilai"], "25 orang");

    // Tolak → tidak bisa disetujui lagi.
    app.post(&format!("/api/usulan-sumber-data/{uid}/tolak"))
        .acting_as(&user)
        .json(json!({}))
        .await
        .assert_ok();
    app.post(&format!("/api/usulan-sumber-data/{uid}/setujui"))
        .acting_as(&user)
        .json(json!({}))
        .await
        .assert_status(422);
    assert_eq!(FaktaSumberData::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn drift_saat_ganti_berkas_dan_hapus_dokumen(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let a = Usaha::utama().await.unwrap();
    let _http = pasang_ai(BALASAN_AI).await;
    let dok_id = unggah(&app, &user, a.id, "rundown.txt", ISI_RUNDOWN.as_bytes()).await;
    ekstrak(&app, &user, dok_id).await.assert_status(202);
    let usulan = daftar_usulan(&app, &user, a.id).await;
    let uid = usulan.iter().find(|u| u["kunci"] == "kuota_peserta").unwrap()["id"]
        .as_u64()
        .unwrap();
    app.post(&format!("/api/usulan-sumber-data/{uid}/setujui"))
        .acting_as(&user)
        .json(json!({}))
        .await
        .assert_created();
    let fakta_id = FaktaSumberData::query().first().await.unwrap().unwrap().id;

    // Ganti berkas: teks baru tidak lagi memuat kutipan → perlu ditinjau.
    let resp = app
        .post(&format!("/api/dokumen/{dok_id}/ganti-berkas"))
        .acting_as(&user)
        .attach(
            "berkas",
            Attachment::from_data(ISI_RUNDOWN_BARU.as_bytes().to_vec(), "rundown-baru.txt"),
        )
        .await;
    resp.assert_ok();
    let f = FaktaSumberData::find(fakta_id).await.unwrap().unwrap();
    assert!(f.perlu_ditinjau, "kutipan hilang harus menandai fakta perlu ditinjau");
    // Nilai TIDAK berubah diam-diam.
    assert_eq!(f.nilai, "20 orang");

    // Pemilik menandai sudah ditinjau → lencana hilang.
    app.patch(&format!("/api/fakta-sumber-data/{fakta_id}"))
        .acting_as(&user)
        .json(json!({ "perlu_ditinjau": false }))
        .await
        .assert_ok();
    let f = FaktaSumberData::find(fakta_id).await.unwrap().unwrap();
    assert!(!f.perlu_ditinjau);

    // Dokumen dihapus → fakta tetap hidup, ditandai lagi, provenans kosong.
    app.delete(&format!("/api/dokumen/{dok_id}"))
        .acting_as(&user)
        .await
        .assert_no_content();
    let f = FaktaSumberData::find(fakta_id).await.unwrap().unwrap();
    assert!(f.perlu_ditinjau, "dokumen terhapus harus menandai fakta");
    assert_eq!(f.dokumen_id, None);
    assert_eq!(f.nilai, "20 orang");
}

#[laravel::test]
async fn isolasi_ekstrak_antar_usaha(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let a = Usaha::utama().await.unwrap();
    let b = usaha_lain().await;
    let _http = pasang_ai(BALASAN_AI).await;
    let dok_id = unggah(&app, &user, a.id, "rundown.txt", ISI_RUNDOWN.as_bytes()).await;
    ekstrak(&app, &user, dok_id).await.assert_status(202);

    // Antrean usaha B kosong; fakta B kosong; placeholder B tidak teratasi.
    assert!(daftar_usulan(&app, &user, b.id).await.is_empty());
    let resp = app
        .get(&format!("/api/fakta-sumber-data?usaha_id={}", b.id))
        .acting_as(&user)
        .await;
    resp.assert_ok();
    assert_eq!(resp.json()["data"]["total"], 0);
    let usulan = daftar_usulan(&app, &user, a.id).await;
    let uid = usulan.iter().find(|u| u["kunci"] == "kuota_peserta").unwrap()["id"]
        .as_u64()
        .unwrap();
    app.post(&format!("/api/usulan-sumber-data/{uid}/setujui"))
        .acting_as(&user)
        .json(json!({}))
        .await
        .assert_created();
    assert!(
        app::bank::render("Kuota: {{kuota_peserta}}", b.id).await.is_err(),
        "fakta usaha A tidak boleh mengisi placeholder usaha B"
    );
    assert!(app::bank::render("Kuota: {{kuota_peserta}}", a.id).await.is_ok());
}

/// Balasan AI bermasalah (pola kegagalan live 2026-12-05): entri
/// "tidak disebutkan", kutipan beda spasi tipis dari dokumen, lalu
/// array TERPOTONG di tengah objek ketiga.
const BALASAN_AI_TERPUTONG: &str = r#"[
  {"kunci": "biaya_pendaftaran", "label": "Biaya Pendaftaran", "nilai": "Rp25.000 per orang", "kutipan_sumber": "Biaya pendaftaran Rp 25.000 per orang."},
  {"kunci": "kuota_acara", "label": "Kuota Acara", "nilai": "tidak disebutkan", "kutipan_sumber": "Kuota peserta kopdar adalah 20 orang."},
  {"kunci": "lokasi_kopdar", "label": "Lokasi Kopdar", "nilai": "Arrah Pulang Coffee, Berkoh", "kutipan_sumber": "di Arrah Pulang Co"#;

const ISI_DENGAN_HARGA: &str = "Pengumuman Kopdar Komunitas\n\nBiaya pendaftaran Rp25.000 per orang. Kuota peserta kopdar adalah 20 orang. Acara digelar di Arrah Pulang Coffee, Berkoh untuk seluruh anggota komunitas yang sudah terdaftar resmi di situs komunitas Purwokerto dan sekitarnya.";

#[laravel::test]
async fn ekstrak_selamatkan_terpotong_dan_perbaiki_kutipan(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let a = Usaha::utama().await.unwrap();
    let _http = pasang_ai(BALASAN_AI_TERPUTONG).await;
    let dok_id = unggah(&app, &user, a.id, "harga.txt", ISI_DENGAN_HARGA.as_bytes()).await;

    let resp = ekstrak(&app, &user, dok_id).await;
    resp.assert_status(202);
    // Hanya 1 usulan sah: biaya (terselamatkan + kutipannya diperbaiki).
    // Entri "tidak disebutkan" dibuang; objek terpotong tidak lolos.
    let usulan = daftar_usulan(&app, &user, a.id).await;
    assert_eq!(usulan.len(), 1);
    let biaya = &usulan[0];
    assert_eq!(biaya["kunci"], "biaya_pendaftaran");
    assert_eq!(
        biaya["kutipan_valid"], true,
        "kutipan beda spasi harus diperbaiki jadi valid: {biaya}"
    );
    // Kutipan tersimpan adalah potongan persis dari dokumen (remasan
    // alfanumerik: berhenti di karakter alfanumerik terakhir).
    assert_eq!(biaya["kutipan_sumber"], "Biaya pendaftaran Rp25.000 per orang");
    assert!(biaya["potongan_id"].as_u64().is_some());
}
