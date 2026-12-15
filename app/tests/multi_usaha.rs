//! Nomor multi-usaha (perintah pemilik 2026-12-05): pivot nomor_usaha
//! + routing GABUNG PENGETAHUAN di putuskan_jawaban_multi — bank lintas
//!   usaha dirender dari sumber usaha PEMILIK entri, dokumen lintas
//!   himpunan, persona & tak-terjawab mengikuti usaha utama.

use std::sync::{Arc, Mutex};

use laravel::http::client;
use laravel::model::{create, update};
use laravel::testing::prelude::*;

use app::models::{
    BankJawaban, DokumenPengetahuan, FaktaSumberData, FungsiAi, KoneksiKirim, LogAutoreply, Nomor, NomorUsaha, Percakapan, Persona,
    PertanyaanTakTerjawab, PotonganDokumen, ProviderAi, Usaha,
};

async fn usaha(nama: &str, slug: &str) -> Usaha {
    create!(Usaha {
        nama: nama,
        slug: slug,
        status_tenant: "aktif",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap()
}

async fn bank(usaha_id: u64, pemicu: &str, jawaban: &str) {
    create!(BankJawaban {
        usaha_id: usaha_id,
        pemicu: pemicu,
        jawaban: jawaban,
        kata_unit: None,
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
}

/// Fakta resmi (sumber internal jenis dokumen) untuk placeholder render.
async fn fakta(usaha_id: u64, kunci: &str, nilai: &str) {
    let sumber = app::sumber::ekstrak::sumber_internal(usaha_id).await.unwrap();
    create!(FaktaSumberData {
        usaha_id: usaha_id,
        sumber_data_id: sumber.id,
        kunci: kunci,
        label: kunci,
        nilai: nilai,
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
}

async fn dokumen(usaha_id: u64, nama: &str, isi: &str) {
    let d = create!(DokumenPengetahuan {
        usaha_id: usaha_id,
        nama: nama,
        nama_file: nama,
        tipe: "txt",
        hash_isi: format!("hash-{nama}"),
        status: "siap",
        aktif: true,
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let p = create!(PotonganDokumen {
        dokumen_id: d.id,
        usaha_id: usaha_id,
        isi: isi,
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    app::pengetahuan::indeks_potongan(&p).await.unwrap();
}

#[laravel::test]
async fn bank_gabungan_render_dari_sumber_usaha_pemilik_entri(app: Application) {
    let _ = &app;
    let a = usaha("Cuci A", "cuci-a").await;
    let b = usaha("Potong B", "potong-b").await;
    bank(a.id, "harga cuci mobil berapa", "Cuci mobil di A mulai Rp50.000 kak").await;
    bank(
        b.id,
        "harga potong rambut berapa",
        "Potong rambut di B cuma {{harga_potong}} kak",
    )
    .await;
    // Kunci yang sama ada di KEDUA usaha dengan nilai berbeda: render
    // harus memakai sumber usaha pemilik entri (B), BUKAN usaha utama.
    fakta(a.id, "harga_potong", "Rp99.999").await;
    fakta(b.id, "harga_potong", "Rp30.000").await;

    let konteks = vec![(true, "harga potong rambut berapa".to_owned())];
    let k = app::autoreply::putuskan_jawaban_multi(a.id, &[a.id, b.id], "harga potong rambut berapa", &konteks, "live")
        .await;
    assert_eq!(k.sumber, app::autoreply::SumberJawaban::Bank);
    assert_eq!(k.teks.as_deref(), Some("Potong rambut di B cuma Rp30.000 kak"));

    // Pertanyaan milik A tetap dijawab entri A.
    let konteks = vec![(true, "harga cuci mobil berapa".to_owned())];
    let k =
        app::autoreply::putuskan_jawaban_multi(a.id, &[a.id, b.id], "harga cuci mobil berapa", &konteks, "live").await;
    assert_eq!(k.sumber, app::autoreply::SumberJawaban::Bank);
    assert_eq!(k.teks.as_deref(), Some("Cuci mobil di A mulai Rp50.000 kak"));
}

#[laravel::test]
async fn dokumen_gabungan_memuat_potongan_kedua_usaha(app: Application) {
    let _ = &app;
    let a = usaha("Cuci A", "cuci-a").await;
    let b = usaha("Potong B", "potong-b").await;
    dokumen(
        a.id,
        "katalog-a.txt",
        "Garansi mesin cuci berlaku 12 bulan sejak tanggal pembelian untuk semua unit di toko A.",
    )
    .await;
    dokumen(
        b.id,
        "katalog-b.txt",
        "Garansi gunting cukur berlaku 6 bulan sejak tanggal pembelian untuk semua alat di toko B.",
    )
    .await;

    let gabung = app::pengetahuan::konteks_multi(&[a.id, b.id], "garansi berlaku berapa bulan").await;
    let gabung = gabung.expect("konteks gabungan tidak boleh kosong");
    assert!(gabung.contains("12 bulan"), "{gabung}");
    assert!(gabung.contains("6 bulan"), "{gabung}");
    // Label sumber menyebut usaha pemilik potongan.
    assert!(gabung.contains("Cuci A"), "{gabung}");
    assert!(gabung.contains("Potong B"), "{gabung}");

    // Isolasi lama tetap: konteks tunggal A tidak memuat potongan B.
    let tunggal = app::pengetahuan::konteks(a.id, "garansi berlaku berapa bulan")
        .await
        .expect("konteks A tidak boleh kosong");
    assert!(tunggal.contains("12 bulan"), "{tunggal}");
    assert!(!tunggal.contains("6 bulan"), "{tunggal}");
}

#[laravel::test]
async fn persona_dan_tak_terjawab_mengikuti_usaha_utama(app: Application) {
    let _ = &app;
    let a = usaha("Cuci A", "cuci-a").await;
    let b = usaha("Potong B", "potong-b").await;
    create!(Persona {
        usaha_id: a.id,
        nama: "Sinta",
        karakter: "ceria dan hangat",
        gaya_bahasa: "santai; panggil pelanggan 'Kak'",
    })
    .await
    .unwrap();
    create!(Persona {
        usaha_id: b.id,
        nama: "Bima",
        karakter: "tegas dan singkat",
        gaya_bahasa: "formal",
    })
    .await
    .unwrap();
    let provider = create!(ProviderAi {
        nama: "AI Uji",
        metode_auth: "api_key",
        base_url: Some("https://ai.contoh.id/v1"),
        api_key: Some("kunci-ai-1"),
        status_koneksi: "terhubung",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    create!(FungsiAi {
        fungsi: "balas",
        provider_ai_id: Some(provider.id),
        model: Some("model-x"),
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let rekaman = Arc::new(Mutex::new(Vec::new()));
    let _http = client::fake().with("ai.contoh.id/v1/chat/completions", {
        let rekaman = rekaman.clone();
        move |req: &client::Request| {
            let sistem = req.data()["messages"][0]["content"].as_str().unwrap_or("").to_owned();
            rekaman.lock().unwrap().push(sistem);
            client::response().json(serde_json::json!({
                "choices": [{ "message": { "content": "Siap Kak, aku bantu ya" } }]
            }))
        }
    });

    // Tidak ada bank/dokumen yang cocok → AI dengan persona PRIMER (A).
    let konteks = vec![(true, "apakah bisa antar jemput kendaraan".to_owned())];
    let k = app::autoreply::putuskan_jawaban_multi(
        a.id,
        &[a.id, b.id],
        "apakah bisa antar jemput kendaraan",
        &konteks,
        "live",
    )
    .await;
    assert_eq!(k.sumber, app::autoreply::SumberJawaban::Ai);
    let terkirim = rekaman.lock().unwrap();
    assert_eq!(terkirim.len(), 1);
    assert!(terkirim[0].contains("Nama kamu Sinta"), "prompt: {}", terkirim[0]);
    assert!(!terkirim[0].contains("Bima"), "prompt: {}", terkirim[0]);

    // Tak-terjawab tercatat HANYA di usaha utama.
    let semua = PertanyaanTakTerjawab::query().get().await.unwrap();
    assert_eq!(semua.len(), 1);
    assert_eq!(semua[0].usaha_id, a.id);
}

#[laravel::test]
async fn tetapkan_usaha_invariant_pivot_dan_cermin(app: Application) {
    let _ = &app;
    let a = usaha("Cuci A", "cuci-a").await;
    let b = usaha("Potong B", "potong-b").await;
    let c = usaha("Kopi C", "kopi-c").await;
    let mut n = create!(Nomor {
        nomor: "6281234567890",
        jalur: "unofficial",
        status: "connected",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();

    // Utama tidak termasuk himpunan → ditolak, keadaan tidak berubah.
    assert!(n.tetapkan_usaha(&[a.id, b.id], Some(c.id)).await.is_err());
    assert!(NomorUsaha::query().get().await.unwrap().is_empty());
    assert!(n.usaha_id.is_none());

    // Pasang [A, B] dengan utama B: pivot dua baris (satu utama),
    // cermin = B, daftar terurut utama-dulu.
    n.tetapkan_usaha(&[a.id, b.id], Some(b.id)).await.unwrap();
    assert_eq!(n.usaha_id, Some(b.id));
    let daftar = n.daftar_usaha().await.unwrap();
    assert_eq!(daftar.len(), 2);
    assert_eq!(daftar[0].usaha_id, b.id);
    assert!(daftar[0].utama);
    assert_eq!(daftar[1].usaha_id, a.id);
    assert!(!daftar[1].utama);
    assert_eq!(n.himpunan_usaha_id().await, vec![b.id, a.id]);
    assert_eq!(n.usaha_utama_id().await, Some(b.id));

    // Tanpa utama eksplisit: utama lama (B) dipertahankan walau urutan
    // himpunan berubah dan anggota bertambah.
    n.tetapkan_usaha(&[c.id, a.id, b.id], None).await.unwrap();
    assert_eq!(n.usaha_id, Some(b.id));
    assert_eq!(n.himpunan_usaha_id().await, vec![b.id, c.id, a.id]);

    // Lepas semua: pivot kosong, cermin NULL.
    n.tetapkan_usaha(&[], None).await.unwrap();
    assert!(n.usaha_id.is_none());
    assert!(n.daftar_usaha().await.unwrap().is_empty());
    assert!(n.himpunan_usaha_id().await.is_empty());
}

#[laravel::test]
async fn webhook_live_menjawab_dari_usaha_kedua(app: Application) {
    // Jalur live penuh: nomor official ditempel [A (utama), B]; pesan
    // yang cocok dengan bank B dijawab entri B, dan percakapan tetap
    // tercatat di usaha utama A.
    let k = create!(KoneksiKirim {
        nomor: "6287770001111",
        api_key: "kunci-kirim-uji",
        webhook_secret: "secret-uji",
        cakupan: "[]",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let mut n = Nomor::dari_koneksi(&k).await.unwrap();
    let a = usaha("Cuci A", "cuci-a").await;
    let b = usaha("Potong B", "potong-b").await;
    n.tetapkan_usaha(&[a.id, b.id], Some(a.id)).await.unwrap();
    update!(n {
        auto_reply: true,
        aktif: true
    })
    .await
    .unwrap();
    bank(
        b.id,
        "harga potong rambut berapa",
        "Potong rambut di B cuma {{harga_potong}} kak",
    )
    .await;
    fakta(b.id, "harga_potong", "Rp30.000").await;

    let terkirim = Arc::new(Mutex::new(Vec::new()));
    let _http = client::fake().with("api.kirim.ozolab.id/v1/messages", {
        let terkirim = terkirim.clone();
        move |req: &client::Request| {
            terkirim.lock().unwrap().push(req.data().clone());
            client::response().json(serde_json::json!({ "success": true, "data": { "id": "wamid.keluar.multi" } }))
        }
    });
    let sekarang = laravel::now().timestamp().as_second();
    app.post("/webhook/kirim")
        .json(serde_json::json!({
            "nomor": "6287770001111",
            "secret": "secret-uji",
            "pesan": { "id": "m-multi-1", "from": "628111222333", "text": { "body": "harga potong rambut berapa" }, "timestamp": sekarang }
        }))
        .await
        .assert_status(200);
    tunggu_autoreply(0).await;

    let keluar = terkirim.lock().unwrap();
    assert_eq!(keluar.len(), 1);
    assert_eq!(
        keluar[0]["text"]["body"].as_str(),
        Some("Potong rambut di B cuma Rp30.000 kak")
    );
    let p = Percakapan::query().first().await.unwrap().unwrap();
    assert_eq!(p.usaha_id, Some(a.id));
}

#[laravel::test]
async fn himpunan_jatuh_ke_cermin_bila_pivot_kosong(app: Application) {
    // Baris lama yang usaha_id-nya ditulis langsung (tanpa pivot) tetap
    // dianggap menempel pada usaha itu sebagai utama — perilaku lama
    // tidak berubah untuk data pra-migrasi yang belum disentuh API.
    let _ = &app;
    let a = usaha("Cuci A", "cuci-a").await;
    let n = create!(Nomor {
        nomor: "6281234567891",
        jalur: "official",
        usaha_id: Some(a.id),
        status: "terhubung",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    assert_eq!(n.himpunan_usaha_id().await, vec![a.id]);
    assert_eq!(n.usaha_utama_id().await, Some(a.id));
    let daftar = n.daftar_usaha().await.unwrap();
    assert_eq!(daftar.len(), 1);
    assert!(daftar[0].utama);
}

/// Webhook Kirim menjalankan auto-reply di latar (Kirim hanya menunggu 10
/// detik). Tunggu sampai mesin mencatat keputusannya di `log_autoreply`.
async fn tunggu_autoreply(sebelum: usize) {
    for _ in 0..200 {
        if LogAutoreply::query().get().await.unwrap().len() > sebelum {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("auto-reply latar tidak selesai dalam 2 detik");
}
