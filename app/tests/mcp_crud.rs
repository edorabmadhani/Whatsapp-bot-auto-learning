use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use app::models::{
    DokumenPengetahuan, FaktaSumberData, Grup, GrupSinonim, JejakMcp, KataKamus, Nomor, PertanyaanTakTerjawab,
    SesiLatihan, SumberData, Usaha, User, UsulanBank, UsulanSinonim, UsulanSumberData,
};

async fn buat_token(app: &Application, user: &User) -> String {
    let response = app
        .post("/api/mcp/token")
        .acting_as(user)
        .json(json!({ "nama": "uji-crud", "cakupan": "baca+ubah" }))
        .await;
    response.assert_created();
    response.json()["data"]["token"].as_str().unwrap().to_owned()
}

async fn panggil(app: &Application, token: &str, nama: &str, arg: Value) -> Value {
    let resp = app
        .post("/mcp")
        .header("authorization", &format!("Bearer {token}"))
        .json(
            json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": nama, "arguments": arg } }),
        )
        .await;
    resp.assert_ok();
    resp.json()
}

fn hasil(body: &Value) -> Value {
    assert!(body["result"].is_object(), "tool harus sukses: {body}");
    let teks = body["result"]["content"][0]["text"].as_str().unwrap();
    serde_json::from_str(teks).unwrap()
}

fn alasan() -> &'static str {
    "uji sapuan CRUD"
}

#[laravel::test]
async fn sapuan_crud_semua_resource(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let token = buat_token(&app, &user).await;

    // Pengaturan: baca + ubah ke mode multi (syarat tambah usaha).
    let p = hasil(&panggil(&app, &token, "baca_pengaturan", json!({})).await);
    assert!(p["mode_jalur"].is_string());
    hasil(
        &panggil(
            &app,
            &token,
            "ubah_pengaturan",
            json!({ "mode_usaha": "multi", "nomor_pemilik": "6281234567890", "alasan": alasan() }),
        )
        .await,
    );

    // Usaha: tambah -> baca -> ubah -> (dihapus di akhir).
    let u = hasil(
        &panggil(
            &app,
            &token,
            "tambah_usaha",
            json!({ "nama": "Usaha Sapuan", "alasan": alasan() }),
        )
        .await,
    );
    let usaha_id = u["id"].as_u64().unwrap();
    let u = hasil(&panggil(&app, &token, "baca_usaha", json!({ "usaha_id": usaha_id })).await);
    assert_eq!(u["nama"], json!("Usaha Sapuan"));
    let u = hasil(
        &panggil(
            &app,
            &token,
            "ubah_usaha",
            json!({ "usaha_id": usaha_id, "nama": "Usaha Sapuan Baru", "alasan": alasan() }),
        )
        .await,
    );
    assert_eq!(u["nama"], json!("Usaha Sapuan Baru"));

    // Provider: tambah (api_key tersamar di keluaran) -> baca -> ubah -> fungsi.
    let rahasia = "sk-uji-rahasia-1234567890";
    let pv = hasil(
        &panggil(
            &app,
            &token,
            "tambah_provider",
            json!({ "nama": "Provider Uji", "api_key": rahasia, "base_url": "https://ai.contoh.id/v1", "alasan": alasan() }),
        )
        .await,
    );
    let provider_id = pv["id"].as_u64().unwrap();
    assert!(
        !pv.to_string().contains(rahasia),
        "api_key tidak boleh tampil utuh: {pv}"
    );
    hasil(
        &panggil(
            &app,
            &token,
            "ubah_fungsi_ai",
            json!({ "fungsi": "balas", "provider_ai_id": provider_id, "model": "model-uji", "alasan": alasan() }),
        )
        .await,
    );
    let f = hasil(&panggil(&app, &token, "daftar_fungsi_ai", json!({})).await);
    assert!(
        f["fungsi_ai"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["fungsi"] == "balas" && x["model"] == "model-uji"),
        "{f}"
    );

    // Bank: daftar + hapus.
    let b = hasil(
        &panggil(
            &app,
            &token,
            "tambah_bank",
            json!({ "usaha_id": usaha_id, "pemicu": "sapuan", "jawaban": "Jawaban sapuan", "alasan": alasan() }),
        )
        .await,
    );
    let bank_id = b["id"].as_u64().unwrap();
    let daftar = hasil(&panggil(&app, &token, "daftar_bank", json!({ "usaha_id": usaha_id })).await);
    assert_eq!(daftar["bank"].as_array().unwrap().len(), 1);
    hasil(
        &panggil(
            &app,
            &token,
            "hapus_bank",
            json!({ "bank_id": bank_id, "alasan": alasan() }),
        )
        .await,
    );
    assert!(app::models::BankJawaban::find(bank_id).await.unwrap().is_none());

    // Sumber data: tambah -> baca (token tersamar) -> ubah -> hapus.
    let s = hasil(
        &panggil(
            &app,
            &token,
            "tambah_sumber",
            json!({ "usaha_id": usaha_id, "nama": "Sumber Uji", "url": "https://data.contoh.id", "jenis": "http", "token": "token-sumber-rahasia", "alasan": alasan() }),
        )
        .await,
    );
    let sumber_id = s["id"].as_u64().unwrap();
    assert!(!s.to_string().contains("token-sumber-rahasia"), "{s}");
    let s = hasil(
        &panggil(
            &app,
            &token,
            "ubah_sumber",
            json!({ "sumber_id": sumber_id, "nama": "Sumber Uji 2", "alasan": alasan() }),
        )
        .await,
    );
    assert_eq!(s["nama"], json!("Sumber Uji 2"));

    // Fakta: tanam langsung -> daftar -> ubah -> hapus.
    let fakta = create!(FaktaSumberData {
        usaha_id: usaha_id,
        sumber_data_id: sumber_id,
        kunci: "kuota_peserta",
        label: "Kuota",
        nilai: "20",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let daftar = hasil(&panggil(&app, &token, "daftar_fakta", json!({ "usaha_id": usaha_id })).await);
    assert_eq!(daftar["fakta"].as_array().unwrap().len(), 1);
    let f2 = hasil(
        &panggil(
            &app,
            &token,
            "ubah_fakta",
            json!({ "fakta_id": fakta.id, "nilai": "25", "alasan": alasan() }),
        )
        .await,
    );
    assert_eq!(f2["nilai"], json!("25"));
    hasil(
        &panggil(
            &app,
            &token,
            "hapus_fakta",
            json!({ "fakta_id": fakta.id, "alasan": alasan() }),
        )
        .await,
    );
    hasil(
        &panggil(
            &app,
            &token,
            "hapus_sumber",
            json!({ "sumber_id": sumber_id, "alasan": alasan() }),
        )
        .await,
    );

    // Dokumen + usulan sumber: tanam dokumen & dua usulan berkunci sama.
    let dok = create!(DokumenPengetahuan {
        usaha_id: usaha_id,
        nama: "Dokumen Uji",
        nama_file: "uji.txt",
        tipe: "txt",
        ukuran: 10,
        hash_isi: "hash-uji",
        status: "siap",
        aktif: true,
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let daftar = hasil(&panggil(&app, &token, "daftar_dokumen", json!({ "usaha_id": usaha_id })).await);
    assert_eq!(daftar["dokumen"].as_array().unwrap().len(), 1);
    let d = hasil(&panggil(&app, &token, "baca_dokumen", json!({ "dokumen_id": dok.id })).await);
    assert_eq!(d["nama"], json!("Dokumen Uji"));

    let buat_usulan = |nilai: &'static str| {
        let dok_id = dok.id;
        async move {
            create!(UsulanSumberData {
                usaha_id: usaha_id,
                dokumen_id: dok_id,
                kunci: "jam_buka",
                label: "Jam Buka",
                nilai: nilai,
                kutipan_sumber: "Kami buka pukul 08.00",
                kutipan_valid: true,
                status: "menunggu",
                dibuat_pada: laravel::now(),
            })
            .await
            .unwrap()
        }
    };
    let us1 = buat_usulan("08.00").await;
    let r = hasil(
        &panggil(
            &app,
            &token,
            "setujui_usulan_sumber",
            json!({ "usulan_id": us1.id, "alasan": alasan() }),
        )
        .await,
    );
    assert_eq!(r["kunci"], json!("jam_buka"));
    let us2 = buat_usulan("09.00").await;
    // Konflik tanpa pilihan -> error bersih; dengan konflik=ganti -> sukses.
    let gagal = panggil(
        &app,
        &token,
        "setujui_usulan_sumber",
        json!({ "usulan_id": us2.id, "alasan": alasan() }),
    )
    .await;
    assert!(gagal["error"].is_object(), "{gagal}");
    let r = hasil(
        &panggil(
            &app,
            &token,
            "setujui_usulan_sumber",
            json!({ "usulan_id": us2.id, "konflik": "ganti", "alasan": alasan() }),
        )
        .await,
    );
    assert_eq!(r["nilai"], json!("09.00"));
    let us3 = buat_usulan("10.00").await;
    hasil(
        &panggil(
            &app,
            &token,
            "tolak_usulan_sumber",
            json!({ "usulan_id": us3.id, "alasan": alasan() }),
        )
        .await,
    );

    // Sinonim: tambah (tool lama) -> cari -> ubah -> usulan -> hapus.
    let g = hasil(
        &panggil(
            &app,
            &token,
            "tambah_sinonim",
            json!({ "usaha_id": usaha_id, "label": "ongkir", "kata": ["ongkir", "biaya kirim"], "alasan": alasan() }),
        )
        .await,
    );
    let grup_sin_id = g["id"].as_u64().unwrap();
    let c = hasil(
        &panggil(
            &app,
            &token,
            "cari_sinonim",
            json!({ "usaha_id": usaha_id, "kata": "ongkir" }),
        )
        .await,
    );
    assert!(c["kandidat"].as_array().map(|a| !a.is_empty()).unwrap_or(false), "{c}");
    let g = hasil(
        &panggil(
            &app,
            &token,
            "ubah_sinonim",
            json!({ "grup_id": grup_sin_id, "kata": ["ongkir", "biaya kirim", "ongkos kirim"], "alasan": alasan() }),
        )
        .await,
    );
    assert_eq!(g["kata"].as_array().unwrap().len(), 3);
    let us = create!(UsulanSinonim {
        usaha_id: usaha_id,
        label: "garansi",
        kata: "[\"garansi\",\"jaminan\"]",
        sumber: "ai",
        status: "menunggu",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    hasil(
        &panggil(
            &app,
            &token,
            "setujui_usulan_sinonim",
            json!({ "usulan_id": us.id, "alasan": alasan() }),
        )
        .await,
    );
    assert!(
        GrupSinonim::query()
            .filter(GrupSinonim::label.eq("garansi"))
            .first()
            .await
            .unwrap()
            .is_some()
    );
    hasil(
        &panggil(
            &app,
            &token,
            "hapus_sinonim",
            json!({ "grup_id": grup_sin_id, "alasan": alasan() }),
        )
        .await,
    );

    // Kata kamus + tak terjawab.
    create!(KataKamus {
        usaha_id: usaha_id,
        kata: "ongkir",
        frekuensi_dokumen: 3,
        frekuensi_chat: 1,
        punya_grup: true,
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let k = hasil(&panggil(&app, &token, "daftar_kata_kamus", json!({ "usaha_id": usaha_id })).await);
    assert_eq!(k["kata"].as_array().unwrap().len(), 1);
    let tanya = create!(PertanyaanTakTerjawab {
        usaha_id: usaha_id,
        teks: "bisa nego harga?",
        kunci: "bisa nego harga",
        sumber: "live",
        jumlah_kejadian: 1,
        status: "baru",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let t = hasil(
        &panggil(
            &app,
            &token,
            "aksi_tak_terjawab",
            json!({ "pertanyaan_id": tanya.id, "aksi": "bank", "jawaban": "Bisa, kak", "alasan": alasan() }),
        )
        .await,
    );
    assert_eq!(t["status"], json!("sudah_dipetakan"));

    // Template: tambah -> baca -> ubah -> hapus.
    let tp = hasil(
        &panggil(
            &app,
            &token,
            "tambah_template",
            json!({ "usaha_id": usaha_id, "nama": "sapaan", "isi": "Halo {{1}}", "alasan": alasan() }),
        )
        .await,
    );
    let template_id = tp["id"].as_u64().unwrap();
    let tp = hasil(
        &panggil(
            &app,
            &token,
            "ubah_template",
            json!({ "template_id": template_id, "isi": "Halo {{1}}, selamat datang", "alasan": alasan() }),
        )
        .await,
    );
    assert!(tp["isi"].as_str().unwrap().contains("selamat datang"));
    hasil(
        &panggil(
            &app,
            &token,
            "hapus_template",
            json!({ "template_id": template_id, "alasan": alasan() }),
        )
        .await,
    );

    // Nomor: tanam -> baca -> ubah.
    let nomor = create!(Nomor {
        nomor: "6289876543210",
        jalur: "unofficial",
        usaha_id: Some(usaha_id),
        status: "connected",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let n = hasil(&panggil(&app, &token, "baca_nomor", json!({ "nomor_id": nomor.id })).await);
    assert!(n["nomor"].as_str().unwrap().contains("****"), "{n}");
    let n = hasil(
        &panggil(
            &app,
            &token,
            "ubah_nomor",
            json!({ "nomor_id": nomor.id, "label": "Nomor Uji", "alasan": alasan() }),
        )
        .await,
    );
    assert_eq!(n["label"], json!("Nomor Uji"));

    // Grup: tanam -> ubah.
    let grup = create!(Grup {
        nomor_id: nomor.id,
        usaha_id: Some(usaha_id),
        jid: "120363111222@g.us",
        nama: "Grup Sapuan",
        direkam: false,
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let gr = hasil(
        &panggil(
            &app,
            &token,
            "ubah_grup",
            json!({ "grup_id": grup.id, "direkam": true, "jam_terbit": "06:00", "alasan": alasan() }),
        )
        .await,
    );
    assert_eq!(gr["direkam"], json!(true));
    assert_eq!(gr["jam_terbit"], json!("06:00"));

    // Latihan: tanam sesi + usulan -> daftar -> setujui.
    let sesi = create!(SesiLatihan {
        usaha_id: usaha_id,
        mode: "latihan",
        status: "selesai",
        jumlah_giliran: 3,
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let usulan = create!(UsulanBank {
        sesi_id: sesi.id,
        pemicu: "nego",
        jawaban: "Bisa nego kak",
        status: "menunggu",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let daftar = hasil(&panggil(&app, &token, "daftar_usulan_bank", json!({ "sesi_id": sesi.id })).await);
    assert_eq!(daftar["usulan"].as_array().unwrap().len(), 1);
    hasil(
        &panggil(
            &app,
            &token,
            "setujui_usulan_bank",
            json!({ "sesi_id": sesi.id, "usulan_id": usulan.id, "alasan": alasan() }),
        )
        .await,
    );

    // Token & klien: daftar + cabut token statis kedua; klien OAuth kosong->ada.
    let daftar = hasil(&panggil(&app, &token, "daftar_token_mcp", json!({})).await);
    assert_eq!(daftar["token"].as_array().unwrap().len(), 1);
    let klien = hasil(&panggil(&app, &token, "daftar_klien_oauth", json!({})).await);
    assert_eq!(klien["klien"].as_array().unwrap().len(), 0);

    // Provider & usaha dihapus terakhir.
    hasil(
        &panggil(
            &app,
            &token,
            "hapus_provider",
            json!({ "provider_id": provider_id, "alasan": alasan() }),
        )
        .await,
    );
    hasil(
        &panggil(
            &app,
            &token,
            "hapus_usaha",
            json!({ "usaha_id": usaha_id, "alasan": alasan() }),
        )
        .await,
    );
    assert!(Usaha::find(usaha_id).await.unwrap().is_none());

    // Jejak: semua panggilan ubah tercatat ok, rahasia tidak bocor ke jejak.
    let jejak = JejakMcp::query().get().await.unwrap();
    assert!(
        jejak.iter().filter(|j| j.hasil == "ok").count() >= 20,
        "jejak ok harus banyak"
    );
    assert!(
        jejak
            .iter()
            .all(|j| !j.argumen.clone().unwrap_or_default().contains(rahasia)),
        "api_key tidak boleh muncul di jejak"
    );
    assert!(
        jejak.iter().any(|j| j.tool == "hapus_usaha" && j.hasil == "ok"),
        "jejak hapus_usaha harus ada"
    );
}

#[laravel::test]
async fn mutasi_tanpa_alasan_ditolak(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let token = buat_token(&app, &user).await;
    let body = panggil(&app, &token, "tambah_template", json!({ "nama": "x", "isi": "y" })).await;
    assert_eq!(body["error"]["code"], json!(-32602), "{body}");
    let jejak = JejakMcp::query().get().await.unwrap();
    assert!(jejak.iter().any(|j| j.tool == "tambah_template" && j.hasil == "gagal"));
}

#[laravel::test]
async fn mutasi_alasan_placeholder_ditolak(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let token = buat_token(&app, &user).await;
    for alasan in ["test", "coba", "asdf", "aaa", "---", "x"] {
        let body = panggil(
            &app,
            &token,
            "tambah_template",
            json!({ "nama": "x", "isi": "y", "alasan": alasan }),
        )
        .await;
        assert_eq!(
            body["error"]["code"],
            json!(-32602),
            "alasan {alasan:?} harus ditolak: {body}"
        );
    }
    // Alasan pendek yang nyata tetap lolos.
    let body = panggil(
        &app,
        &token,
        "tambah_template",
        json!({ "nama": "Sapaan", "isi": "Halo kak", "alasan": "uji" }),
    )
    .await;
    assert!(body["result"].is_object(), "alasan 'uji' harus lolos: {body}");
}

#[laravel::test]
async fn tambah_nomor_mcp_dua_jalur(app: Application) {
    use laravel::http::client;
    // Registrasi ganda lewat MCP: baris official untuk nomor yang sama
    // tidak menghalangi tambah_nomor (penautan unofficial).
    let user = User::factory().superadmin().create().await.unwrap();
    let token = buat_token(&app, &user).await;
    create!(Nomor {
        nomor: "6281234567890",
        jalur: "official",
        status: "terhubung",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let _http = client::fake().with(
        "127.0.0.1:13716/nomor",
        client::response().json(
            json!({"success":true,"data":{"status":"qr","qr":"QR-MCP","pairing_code":null},"message":null}),
        ),
    );
    let h = hasil(
        &panggil(
            &app,
            &token,
            "tambah_nomor",
            json!({ "nomor": "6281234567890", "alasan": alasan() }),
        )
        .await,
    );
    assert_eq!(h["status"], "qr");
    assert_eq!(Nomor::query().count().await.unwrap(), 2);
    assert!(Nomor::cari("6281234567890", "unofficial").await.unwrap().is_some());
}

#[laravel::test]
async fn putus_nomor_mcp_menandai_terputus_dan_tercatat(app: Application) {
    use laravel::http::client;
    let user = User::factory().superadmin().create().await.unwrap();
    let token = buat_token(&app, &user).await;
    let n = create!(Nomor {
        nomor: "6289876543210",
        jalur: "unofficial",
        status: "connected",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let http = client::fake().with(
        "127.0.0.1:13716/nomor/6289876543210/putus",
        client::response().json(json!({"success":true,"data":{"terputus":true},"message":null})),
    );
    let h = hasil(
        &panggil(
            &app,
            &token,
            "putus_nomor",
            json!({ "nomor_id": n.id, "alasan": alasan() }),
        )
        .await,
    );
    assert_eq!(h["terputus"], true);
    http.assert_sent_count(1);
    // Baris DIPERTAHANKAN sebagai terputus (beda dengan hapus_nomor).
    let segar = Nomor::find(n.id).await.unwrap().unwrap();
    assert_eq!(segar.status, "terputus");
    let jejak = JejakMcp::query().get().await.unwrap();
    assert!(
        jejak.iter().any(|j| j.tool == "putus_nomor" && j.hasil == "ok"),
        "panggilan putus_nomor harus tercatat di jejak"
    );
}

#[laravel::test]
async fn putus_nomor_mcp_menolak_official(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let token = buat_token(&app, &user).await;
    let n = create!(Nomor {
        nomor: "6289876543211",
        jalur: "official",
        status: "terhubung",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let body = panggil(
        &app,
        &token,
        "putus_nomor",
        json!({ "nomor_id": n.id, "alasan": alasan() }),
    )
    .await;
    assert!(body["error"].is_object(), "nomor official harus ditolak: {body}");
    assert_eq!(Nomor::find(n.id).await.unwrap().unwrap().status, "terhubung");
}
