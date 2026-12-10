use laravel::testing::prelude::*;
use serde_json::{Value, json};

use app::models::{BankJawaban, GrupSinonim, JejakMcp, PesanLatihan, SesiLatihan, Usaha, User, UsulanBank};

async fn buat_token(app: &Application, user: &User, cakupan: &str) -> String {
    let response = app
        .post("/api/mcp/token")
        .acting_as(user)
        .json(json!({ "nama": "uji-massal", "cakupan": cakupan }))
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

fn galat(body: &Value) -> String {
    body["error"]["message"].as_str().unwrap_or("").to_owned()
}

const ALASAN: &str = "uji impor massal";

#[laravel::test]
async fn bank_massal_sukses_sebagian_dan_batas(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let token = buat_token(&app, &user, "baca+ubah").await;
    let u = Usaha::utama().await.unwrap();

    // 100 entri: 98 valid + 2 rusak → sukses sebagian, bukan gagal total.
    let mut entri: Vec<Value> = (0..98)
        .map(|i| json!({ "pemicu": format!("tanya {i}"), "jawaban": format!("jawab {i}") }))
        .collect();
    entri.push(json!({ "pemicu": "", "jawaban": "tanpa pemicu" }));
    entri.push(json!({ "jawaban": "tanpa pemicu sama sekali" }));
    let r = hasil(
        &panggil(
            &app,
            &token,
            "tambah_bank_massal",
            json!({ "usaha_id": u.id, "entri": entri, "alasan": ALASAN }),
        )
        .await,
    );
    assert_eq!(r["total"], 100);
    assert_eq!(r["sukses"], 98);
    assert_eq!(r["gagal"], 2);
    assert_eq!(r["hasil"][98]["sukses"], false);
    let jumlah = BankJawaban::query()
        .filter(BankJawaban::usaha_id.eq(u.id))
        .count()
        .await
        .unwrap();
    assert_eq!(jumlah, 98);

    // Jejak: 1 baris handler + 1 baris rincian berisi peta id.
    let jejak = JejakMcp::query()
        .filter(JejakMcp::tool.eq("tambah_bank_massal"))
        .get()
        .await
        .unwrap();
    assert_eq!(jejak.len(), 2);
    assert!(jejak.iter().any(|j| j.nama_token == "(rincian massal)"));

    // Melebihi batas 100 → ditolak tegas.
    let banyak: Vec<Value> = (0..101)
        .map(|i| json!({ "pemicu": format!("x{i}"), "jawaban": "y" }))
        .collect();
    let body = panggil(
        &app,
        &token,
        "tambah_bank_massal",
        json!({ "usaha_id": u.id, "entri": banyak, "alasan": ALASAN }),
    )
    .await;
    assert!(galat(&body).contains("maksimum 100"), "pesan batas harus jelas: {body}");
}

#[laravel::test]
async fn sinonim_dan_fakta_massal(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let token = buat_token(&app, &user, "baca+ubah").await;
    let u = Usaha::utama().await.unwrap();

    let r = hasil(
        &panggil(
            &app,
            &token,
            "tambah_sinonim_massal",
            json!({
                "usaha_id": u.id,
                "grup": [
                    { "label": "ongkir", "kata": ["ongkir", "ongkos kirim", "biaya pengiriman"] },
                    { "label": "rusak", "kata": ["sendirian"] },
                    { "label": "garansi", "kata": ["garansi", "jaminan"] }
                ],
                "alasan": ALASAN
            }),
        )
        .await,
    );
    assert_eq!(r["sukses"], 2);
    assert_eq!(r["gagal"], 1);
    let grup = GrupSinonim::query()
        .filter(GrupSinonim::usaha_id.eq(u.id))
        .count()
        .await
        .unwrap();
    assert_eq!(grup, 2);

    let r = hasil(
        &panggil(
            &app,
            &token,
            "tambah_fakta_massal",
            json!({
                "usaha_id": u.id,
                "entri": [
                    { "kunci": "kuota_peserta", "nilai": "30", "label": "Kuota Peserta" },
                    { "kunci": "kuota_peserta", "nilai": "99" },
                    { "kunci": "lokasi_kopdar", "nilai": "Arrah Coffee" }
                ],
                "alasan": ALASAN
            }),
        )
        .await,
    );
    assert_eq!(r["sukses"], 2, "duplikat kunci dalam batch harus gagal per item: {r}");
    assert_eq!(r["gagal"], 1);
}

#[laravel::test]
async fn impor_latihan_idempoten_dan_rujukan(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let token = buat_token(&app, &user, "baca+ubah").await;
    let u = Usaha::utama().await.unwrap();

    // 1) Skenario.
    let skenario = json!({
        "usaha_id": u.id, "alasan": ALASAN,
        "items": [
            { "id_sumber": "sk-1", "mode": "ujian", "topik": "harga", "jumlah_giliran": 3 },
            { "id_sumber": "sk-2", "mode": "latihan", "topik": "jadwal" },
            { "mode": "ujian" }
        ]
    });
    let r = hasil(&panggil(&app, &token, "impor_skenario_massal", skenario.clone()).await);
    assert_eq!(r["dibuat"], 2);
    assert_eq!(r["gagal"], 1);
    let sesi1 = r["hasil"][0]["id_baru"].as_u64().unwrap();

    // Jalan ulang persis sama → semua dilewati, jumlah baris tidak berubah.
    let r2 = hasil(&panggil(&app, &token, "impor_skenario_massal", skenario).await);
    assert_eq!(r2["dibuat"], 0);
    assert_eq!(r2["dilewati"], 2);
    assert_eq!(r2["hasil"][0]["id_baru"].as_u64().unwrap(), sesi1);
    let jumlah_sesi = SesiLatihan::query()
        .filter(SesiLatihan::usaha_id.eq(u.id))
        .count()
        .await
        .unwrap();
    assert_eq!(jumlah_sesi, 2);

    // Mode timpa memperbarui.
    let r3 = hasil(
        &panggil(
            &app,
            &token,
            "impor_skenario_massal",
            json!({
                "usaha_id": u.id, "alasan": ALASAN, "mode": "timpa",
                "items": [{ "id_sumber": "sk-1", "mode": "ujian", "topik": "harga BARU", "jumlah_giliran": 4 }]
            }),
        )
        .await,
    );
    assert_eq!(r3["ditumpa"], 1);
    let s = SesiLatihan::find(sesi1).await.unwrap().unwrap();
    assert_eq!(s.topik.as_deref(), Some("harga BARU"));

    // 2) Riwayat: rujukan teratasi + tak teratasi + duplikat.
    let riwayat = json!({
        "usaha_id": u.id, "alasan": ALASAN,
        "items": [
            { "id_sumber": "rw-1", "sesi_id_sumber": "sk-1", "peran": "siswa", "isi": "harga berapa" },
            { "id_sumber": "rw-2", "sesi_id_sumber": "sk-1", "peran": "cs", "isi": "Rp25.000", "skor_giliran": 90 },
            { "id_sumber": "rw-3", "sesi_id_sumber": "sk-hantu", "peran": "siswa", "isi": "halo" }
        ]
    });
    let r = hasil(&panggil(&app, &token, "impor_riwayat_latihan_massal", riwayat.clone()).await);
    assert_eq!(r["dibuat"], 2);
    assert_eq!(r["gagal"], 1);
    assert!(r["hasil"][2]["galat"].as_str().unwrap().contains("tidak ditemukan"));
    let r2 = hasil(&panggil(&app, &token, "impor_riwayat_latihan_massal", riwayat).await);
    assert_eq!(r2["dilewati"], 2);
    let jumlah_pesan = PesanLatihan::query()
        .filter(PesanLatihan::sesi_id.eq(sesi1))
        .count()
        .await
        .unwrap();
    assert_eq!(jumlah_pesan, 2);

    // Riwayat tampil lewat API detail sesi (UI latihan).
    let detail = app.get(&format!("/api/latihan/{sesi1}")).acting_as(&user).await;
    detail.assert_ok();
    assert_eq!(detail.json()["data"]["pesan"].as_array().unwrap().len(), 2);

    // 3) Nilai ujian: terapkan, lalu jalan ulang → dilewati; timpa → ditumpa.
    let nilai = json!({
        "usaha_id": u.id, "alasan": ALASAN,
        "items": [
            { "sesi_id_sumber": "sk-1", "skor": 88, "ringkasan_juri": "Bagus" },
            { "sesi_id_sumber": "sk-hantu", "skor": 50 }
        ]
    });
    let r = hasil(&panggil(&app, &token, "impor_nilai_ujian_massal", nilai.clone()).await);
    assert_eq!(r["dibuat"], 1);
    assert_eq!(r["gagal"], 1);
    let s = SesiLatihan::find(sesi1).await.unwrap().unwrap();
    assert_eq!(s.skor, Some(88.0));
    assert_eq!(s.lulus, Some(true));
    assert_eq!(s.status, "selesai");
    let r2 = hasil(&panggil(&app, &token, "impor_nilai_ujian_massal", nilai.clone()).await);
    assert_eq!(r2["dilewati"], 1);
    let mut nilai_timpa = nilai.clone();
    nilai_timpa["mode"] = json!("timpa");
    nilai_timpa["items"] = json!([{ "sesi_id_sumber": "sk-1", "skor": 40 }]);
    let r3 = hasil(&panggil(&app, &token, "impor_nilai_ujian_massal", nilai_timpa).await);
    assert_eq!(r3["ditumpa"], 1);
    let s = SesiLatihan::find(sesi1).await.unwrap().unwrap();
    assert_eq!(s.skor, Some(40.0));
    assert_eq!(s.lulus, Some(false));

    // 4) Koreksi → usulan_bank, status dipertahankan, idempoten.
    let koreksi = json!({
        "usaha_id": u.id, "alasan": ALASAN,
        "items": [
            { "id_sumber": "kor-1", "sesi_id_sumber": "sk-1", "pemicu": "harga berapa", "jawaban": "Rp25.000", "status": "disetujui" },
            { "id_sumber": "kor-2", "sesi_id_sumber": "sk-1", "pemicu": "buka jam berapa", "jawaban": "Jam 08.00" }
        ]
    });
    let r = hasil(&panggil(&app, &token, "impor_koreksi_massal", koreksi.clone()).await);
    assert_eq!(r["dibuat"], 2);
    let usulan = UsulanBank::query()
        .filter(UsulanBank::sesi_id.eq(sesi1))
        .get()
        .await
        .unwrap();
    assert_eq!(usulan.len(), 2);
    assert!(usulan.iter().any(|x| x.status == "disetujui"));
    let r2 = hasil(&panggil(&app, &token, "impor_koreksi_massal", koreksi).await);
    assert_eq!(r2["dilewati"], 2);
}

#[laravel::test]
async fn token_baca_ditolak_dan_tanpa_alasan_ditolak(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let u = Usaha::utama().await.unwrap();

    let token_baca = buat_token(&app, &user, "baca").await;
    let body = panggil(
        &app,
        &token_baca,
        "tambah_bank_massal",
        json!({ "usaha_id": u.id, "entri": [{ "pemicu": "a", "jawaban": "b" }], "alasan": ALASAN }),
    )
    .await;
    assert_eq!(body["error"]["code"], -32001, "token baca harus ditolak scope: {body}");

    let token_tulis = buat_token(&app, &user, "baca+ubah").await;
    let body = panggil(
        &app,
        &token_tulis,
        "impor_skenario_massal",
        json!({ "usaha_id": u.id, "items": [{ "id_sumber": "sk-x" }] }),
    )
    .await;
    assert!(
        galat(&body).contains("alasan wajib"),
        "tanpa alasan harus ditolak: {body}"
    );
}

#[laravel::test]
async fn daftar_tool_memuat_tool_massal(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let token = buat_token(&app, &user, "baca").await;
    let resp = app
        .post("/mcp")
        .header("authorization", &format!("Bearer {token}"))
        .json(json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {} }))
        .await;
    resp.assert_ok();
    let body = resp.json();
    let nama: Vec<&str> = body["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    for wajib in [
        "tambah_bank_massal",
        "tambah_sinonim_massal",
        "tambah_fakta_massal",
        "impor_skenario_massal",
        "impor_riwayat_latihan_massal",
        "impor_nilai_ujian_massal",
        "impor_koreksi_massal",
    ] {
        assert!(nama.contains(&wajib), "tools/list harus memuat {wajib}");
    }
    assert_eq!(nama.len(), 99, "total tool harus 99 (98 lama + putus_nomor): {nama:?}");
}
