use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

use app::models::{
    BankJawaban, FungsiAi, Percakapan, Pesan, PesanLatihan, ProviderAi, SesiLatihan, Usaha, User, UsulanBank,
};

fn chat(teks: &str) -> serde_json::Value {
    serde_json::json!({ "choices": [{ "message": { "role": "assistant", "content": teks } }] })
}

async fn provider(nama: &str, base: &str) -> ProviderAi {
    create!(ProviderAi {
        nama: nama,
        metode_auth: "api_key",
        base_url: Some(base),
        api_key: Some("kunci-uji-1234"),
        status_koneksi: "belum",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap()
}

async fn atur_fungsi(fungsi: &str, provider_id: u64) {
    create!(FungsiAi {
        fungsi: fungsi,
        provider_ai_id: Some(provider_id),
        model: Some("model-x"),
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
}

/// Tiga provider terpisah per fungsi supaya fake bisa dibedakan per peran.
/// Siswa selalu bertanya "harga cuci mobil berapa".
async fn seed_ai(juri: &str) -> client::HttpFake {
    let siswa = provider("Siswa", "https://siswa.contoh.id/v1").await;
    let balas = provider("Balas", "https://balas.contoh.id/v1").await;
    let juri_p = provider("Juri", "https://juri.contoh.id/v1").await;
    atur_fungsi("siswa", siswa.id).await;
    atur_fungsi("balas", balas.id).await;
    atur_fungsi("juri", juri_p.id).await;
    client::fake()
        .with(
            "siswa.contoh.id/v1/chat/completions",
            client::response().json(chat("harga cuci mobil berapa")),
        )
        .with(
            "balas.contoh.id/v1/chat/completions",
            client::response().json(chat("Jawaban AI untuk pelanggan")),
        )
        .with(
            "juri.contoh.id/v1/chat/completions",
            client::response().json(chat(juri)),
        )
}

async fn mulai(app: &Application, user: &User, usaha_id: u64, mode: &str, giliran: u64) -> u64 {
    app.post("/api/latihan")
        .acting_as(user)
        .json(serde_json::json!({ "usaha_id": usaha_id, "mode": mode, "jumlah_giliran": giliran }))
        .await
        .assert_created();
    SesiLatihan::query()
        .order_by(SesiLatihan::id.desc())
        .first()
        .await
        .unwrap()
        .unwrap()
        .id
}

#[laravel::test]
async fn latihan_selesai_bank_lalu_ai_tanpa_kirim(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let u = Usaha::utama().await.unwrap();
    create!(BankJawaban {
        usaha_id: u.id,
        pemicu: "harga cuci mobil berapa",
        jawaban: "Cuci mobil Rp50.000 kak",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let juri = r#"{"skor": null, "ringkasan": "CS menjawab dengan tepat.", "usulan": []}"#;
    let http = seed_ai(juri).await;

    // Giliran 1: pertanyaan siswa cocok bank persis → CS menjawab dari bank.
    let id = mulai(&app, &user, u.id, "latihan", 1).await;
    let sesi = SesiLatihan::find(id).await.unwrap().unwrap();
    assert_eq!(sesi.status, "selesai");
    assert_eq!(sesi.ringkasan_juri.as_deref(), Some("CS menjawab dengan tepat."));
    assert_eq!(sesi.skor, None);
    let pesan = PesanLatihan::query()
        .filter(PesanLatihan::sesi_id.eq(id))
        .order_by(PesanLatihan::id.asc())
        .get()
        .await
        .unwrap();
    let peran: Vec<&str> = pesan.iter().map(|p| p.peran.as_str()).collect();
    assert_eq!(peran, vec!["siswa", "cs", "juri"]);
    assert_eq!(pesan[1].isi, "Cuci mobil Rp50.000 kak");
    // Provider balas TIDAK terpanggil (bank yang menjawab).
    http.assert_not_sent(|req| req.url().contains("balas.contoh.id"));
    // Latihan internal: tidak ada percakapan/pesan jalur sama sekali.
    assert_eq!(Percakapan::query().count().await.unwrap(), 0);
    assert_eq!(Pesan::query().count().await.unwrap(), 0);

    // Sesi kedua tanpa entri bank yang cocok untuk pertanyaan lain:
    // siswa tetap bertanya hal yang sama, jadi hapus kecocokan dengan
    // menonaktifkan entri bank → CS menjawab via AI fungsi balas.
    let mut entri = BankJawaban::query().first().await.unwrap().unwrap();
    laravel::model::update!(entri { aktif: false }).await.unwrap();
    let id2 = mulai(&app, &user, u.id, "latihan", 1).await;
    let pesan2 = PesanLatihan::query()
        .filter(PesanLatihan::sesi_id.eq(id2))
        .order_by(PesanLatihan::id.asc())
        .get()
        .await
        .unwrap();
    assert_eq!(pesan2[1].peran, "cs");
    assert_eq!(pesan2[1].isi, "Jawaban AI untuk pelanggan");
    http.assert_sent(|req| req.url().contains("balas.contoh.id"));
    assert_eq!(Pesan::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn ujian_skor_dan_lulus_ambang(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let u = Usaha::utama().await.unwrap();
    let juri = r#"{"skor": 85, "ringkasan": "Lulus baik", "skor_giliran": [85], "usulan": []}"#;
    let _http = seed_ai(juri).await;
    let id = mulai(&app, &user, u.id, "ujian", 1).await;
    let sesi = SesiLatihan::find(id).await.unwrap().unwrap();
    assert_eq!(sesi.status, "selesai");
    assert_eq!(sesi.skor, Some(85.0));
    assert_eq!(sesi.lulus, Some(true));
    let cs = PesanLatihan::query()
        .filter(PesanLatihan::sesi_id.eq(id) & PesanLatihan::peran.eq("cs"))
        .first()
        .await
        .unwrap()
        .unwrap();
    assert_eq!(cs.skor_giliran, Some(85.0));
}

#[laravel::test]
async fn ujian_skor_rendah_tidak_lulus(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let u = Usaha::utama().await.unwrap();
    let juri = r#"{"skor": 40, "ringkasan": "Belum lulus", "usulan": []}"#;
    let _http = seed_ai(juri).await;
    let id = mulai(&app, &user, u.id, "ujian", 1).await;
    let sesi = SesiLatihan::find(id).await.unwrap().unwrap();
    assert_eq!(sesi.skor, Some(40.0));
    assert_eq!(sesi.lulus, Some(false));
}

#[laravel::test]
async fn usulan_setujui_masuk_bank_dan_tolak_tidak(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let u = Usaha::utama().await.unwrap();
    let juri = r#"{"skor": null, "ringkasan": "Ada koreksi", "usulan": [
        {"pemicu": "harga cuci motor berapa", "jawaban": "Cuci motor Rp25.000 kak", "kata_unit": "motor"},
        {"pemicu": "apakah bisa antar jemput", "jawaban": "Bisa, radius 5 km", "kata_unit": null}
    ]}"#;
    let _http = seed_ai(juri).await;
    let id = mulai(&app, &user, u.id, "latihan", 1).await;
    let usulan = UsulanBank::query()
        .filter(UsulanBank::sesi_id.eq(id))
        .order_by(UsulanBank::id.asc())
        .get()
        .await
        .unwrap();
    assert_eq!(usulan.len(), 2);
    assert!(usulan.iter().all(|x| x.status == "menunggu"));

    // Setujui usulan pertama → baris bank ada dan ketemu mesin kecocokan.
    app.post(&format!("/api/latihan/{id}/usulan/{}/setujui", usulan[0].id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.status", "disetujui");
    let bank = BankJawaban::query().get().await.unwrap();
    assert_eq!(bank.len(), 1);
    let cocok = app::bank::cari_cocok(&bank, "harga cuci motor berapa");
    assert!(cocok.is_some());
    let segar = UsulanBank::find(usulan[0].id).await.unwrap().unwrap();
    assert_eq!(segar.bank_jawaban_id, Some(bank[0].id));
    // Setujui ulang → 422.
    app.post(&format!("/api/latihan/{id}/usulan/{}/setujui", usulan[0].id))
        .acting_as(&user)
        .await
        .assert_status(422);

    // Tolak usulan kedua → tidak ada baris bank baru.
    app.post(&format!("/api/latihan/{id}/usulan/{}/tolak", usulan[1].id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.status", "ditolak");
    assert_eq!(BankJawaban::query().count().await.unwrap(), 1);
}

#[laravel::test]
async fn juri_tidak_terparse_sesi_tetap_selesai(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let u = Usaha::utama().await.unwrap();
    let _http = seed_ai("Penilaian saya: CS cukup sopan, tapi kurang lengkap.").await;
    let id = mulai(&app, &user, u.id, "ujian", 1).await;
    let sesi = SesiLatihan::find(id).await.unwrap().unwrap();
    assert_eq!(sesi.status, "selesai");
    assert_eq!(
        sesi.ringkasan_juri.as_deref(),
        Some("Penilaian saya: CS cukup sopan, tapi kurang lengkap.")
    );
    assert_eq!(sesi.skor, None);
    assert_eq!(sesi.lulus, None);
    assert_eq!(UsulanBank::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn fungsi_siswa_belum_diatur_sesi_galat_bersih(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let u = Usaha::utama().await.unwrap();
    // Tanpa fungsi AI apa pun.
    let id = mulai(&app, &user, u.id, "latihan", 2).await;
    let sesi = SesiLatihan::find(id).await.unwrap().unwrap();
    assert_eq!(sesi.status, "selesai");
    assert_eq!(sesi.ringkasan_juri.as_deref(), Some("fungsi siswa belum diatur"));
    assert_eq!(sesi.selesai_pada.is_some(), true);
    let pesan = PesanLatihan::query()
        .filter(PesanLatihan::sesi_id.eq(id) & PesanLatihan::peran.eq("siswa"))
        .count()
        .await
        .unwrap();
    assert_eq!(pesan, 0);
}

#[laravel::test]
async fn api_latihan_butuh_login(app: Application) {
    app.get("/api/latihan").await.assert_status(401);
    app.post("/api/latihan")
        .json(serde_json::json!({ "usaha_id": 1, "mode": "latihan" }))
        .await
        .assert_status(401);
    app.get("/api/latihan/1").await.assert_status(401);
}

#[laravel::test]
async fn latihan_siswa_model_mati_pulih_via_fallback(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let u = Usaha::utama().await.unwrap();
    create!(BankJawaban {
        usaha_id: u.id,
        pemicu: "harga cuci mobil berapa",
        jawaban: "Cuci mobil Rp50.000 kak",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    // Siswa: model yang diatur sudah mati (410), daftar tersimpan
    // provider punya model lain yang hidup.
    let daftar = serde_json::to_string(&["model-mati", "model-hidup"]).unwrap();
    let siswa = create!(ProviderAi {
        nama: "Siswa",
        metode_auth: "api_key",
        base_url: Some("https://siswa.contoh.id/v1"),
        api_key: Some("kunci-uji-1234"),
        daftar_model: Some(daftar.as_str()),
        status_koneksi: "belum",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    create!(FungsiAi {
        fungsi: "siswa",
        provider_ai_id: Some(siswa.id),
        model: Some("model-mati"),
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let juri_p = provider("Juri", "https://juri.contoh.id/v1").await;
    atur_fungsi("juri", juri_p.id).await;
    let juri = r#"{"skor": null, "ringkasan": "CS menjawab dengan tepat.", "usulan": []}"#;
    let _http = client::fake()
        .with("siswa.contoh.id/v1/chat/completions", |req: &client::Request| {
            if req.data()["model"] == "model-mati" {
                client::response()
                    .status(410)
                    .json(serde_json::json!({ "error": { "message": "model retired" } }))
            } else {
                client::response().json(chat("harga cuci mobil berapa"))
            }
        })
        .with(
            "juri.contoh.id/v1/chat/completions",
            client::response().json(chat(juri)),
        );

    let id = mulai(&app, &user, u.id, "latihan", 1).await;
    let sesi = SesiLatihan::find(id).await.unwrap().unwrap();
    assert_eq!(sesi.status, "selesai");
    // Bukan catatan gagal siswa: juri benar-benar menilai sesi.
    assert_eq!(sesi.ringkasan_juri.as_deref(), Some("CS menjawab dengan tepat."));
    let pesan = PesanLatihan::query()
        .filter(PesanLatihan::sesi_id.eq(id))
        .order_by(PesanLatihan::id.asc())
        .get()
        .await
        .unwrap();
    let peran: Vec<&str> = pesan.iter().map(|p| p.peran.as_str()).collect();
    assert_eq!(peran, vec!["siswa", "cs", "juri"]);
    assert_eq!(pesan[1].isi, "Cuci mobil Rp50.000 kak");
    // Fungsi siswa terpulihkan ke model yang hidup.
    let f = FungsiAi::first_where(FungsiAi::fungsi.eq("siswa"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(f.model.as_deref(), Some("model-hidup"));
}

#[test]
fn parse_juri_toleran_kurung_ekstra_dan_ekor_teks() {
    // Model ceroboh menutup JSON dengan satu kurung berlebih (kasus
    // live sesi ujian 2026-12-05): verdict tetap harus terbaca.
    let teks = "{\"skor\": 80, \"ringkasan\": \"Cukup baik\", \"skor_giliran\": [70, 90], \"usulan\": [], \"usulan_sinonim\": []}}";
    let v = app::latihan::parse_juri(teks).expect("verdict harus terbaca");
    assert_eq!(v.skor, Some(80.0));
    assert_eq!(v.ringkasan, "Cukup baik");
    assert_eq!(v.skor_giliran, vec![70.0, 90.0]);
    // Teks sampah tetap None — tidak ada verdict karangan.
    assert!(app::latihan::parse_juri("bukan json sama sekali").is_none());
}
