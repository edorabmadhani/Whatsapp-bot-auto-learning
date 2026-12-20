use laravel::http::client;
use laravel::model::{create, update};
use laravel::testing::prelude::*;

use app::models::{
    BankJawaban, FungsiAi, KoneksiKirim, LogAutoreply, Nomor, Pengaturan, Percakapan, Pesan, ProviderAi, SerahTerima,
    Usaha,
};

const NOMOR_TOKO: &str = "6281234567890";
const PEMILIK: &str = "6281333344444";

async fn seed(app: &Application, auto_reply: bool, sistem_lama: bool) -> (Nomor, Usaha) {
    let k = create!(KoneksiKirim {
        nomor: NOMOR_TOKO,
        api_key: "kunci-kirim-uji",
        webhook_secret: "secret-uji",
        cakupan: "[]",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let mut n = Nomor::dari_koneksi(&k).await.unwrap();
    let u = Usaha::utama().await.unwrap();
    update!(n {
        usaha_id: Some(u.id),
        auto_reply: auto_reply,
        dipakai_sistem_lama: sistem_lama,
        aktif: true,
    })
    .await
    .unwrap();
    let _ = app;
    (Nomor::find(n.id).await.unwrap().unwrap(), u)
}

async fn kirim_webhook(app: &Application, dari: &str, teks: &str, id: &str) {
    let sekarang = laravel::now().timestamp().as_second();
    let sebelum = LogAutoreply::query().get().await.unwrap().len();
    app.post("/webhook/kirim")
        .json(serde_json::json!({
            "nomor": NOMOR_TOKO,
            "secret": "secret-uji",
            "pesan": { "id": id, "from": dari, "text": { "body": teks }, "timestamp": sekarang }
        }))
        .await
        .assert_ok();
    tunggu_autoreply(sebelum).await;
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

fn fake_kirim() -> laravel::http::client::HttpFake {
    client::fake().with(
        "api.kirim.example.com/v1/messages",
        client::response().json(serde_json::json!({ "success": true, "data": { "id": "wamid.keluar.ar" } })),
    )
}

async fn log_terakhir() -> LogAutoreply {
    LogAutoreply::query()
        .order_by(LogAutoreply::id.desc())
        .first()
        .await
        .unwrap()
        .unwrap()
}

async fn pesan_keluar() -> Vec<Pesan> {
    Pesan::query().filter(Pesan::arah.eq("keluar")).get().await.unwrap()
}

#[laravel::test]
async fn handoff_jeda_record_dan_notify(app: Application) {
    seed(&app, true, false).await;
    Pengaturan::simpan("nomor_pemilik", PEMILIK).await.unwrap();
    let http = fake_kirim();
    kirim_webhook(&app, "628111222333", "bisa nego harga tidak", "wamid.ar1").await;
    let p = Percakapan::query().first().await.unwrap().unwrap();
    assert_eq!(p.status_bot, "jeda");
    let serah = SerahTerima::query().get().await.unwrap();
    assert_eq!(serah.len(), 1);
    assert_eq!(serah[0].kata_pemicu.as_deref(), Some("nego"));
    assert!(serah[0].diberitahu_pada.is_some());
    assert_eq!(log_terakhir().await.keputusan, "handoff");
    // Satu-satunya kirim keluar = notifikasi ke pemilik, bukan balasan pelanggan.
    http.assert_sent_count(1);
    http.assert_sent(|req| {
        let body: serde_json::Value = req.json().unwrap();
        body["to"] == PEMILIK
    });
    assert!(pesan_keluar().await.is_empty());
}

#[laravel::test]
async fn bank_hit_kirim_verbatim(app: Application) {
    let (_, u) = seed(&app, true, false).await;
    create!(BankJawaban {
        usaha_id: u.id,
        pemicu: "harga cuci mobil berapa",
        jawaban: "Cuci mobil mulai Rp50.000 kak",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let http = fake_kirim();
    kirim_webhook(&app, "628111222333", "harga cuci mobil berapa", "wamid.ar2").await;
    let keluar = pesan_keluar().await;
    assert_eq!(keluar.len(), 1);
    assert_eq!(keluar[0].isi.as_deref(), Some("Cuci mobil mulai Rp50.000 kak"));
    let log = log_terakhir().await;
    assert_eq!(log.keputusan, "bank");
    assert_eq!(log.skor_bank, Some(1.0));
    http.assert_sent_count(1);
}

#[laravel::test]
async fn bank_miss_lanjut_ai(app: Application) {
    let (_, u) = seed(&app, true, false).await;
    let _ = u;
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
    let http = client::fake()
        .with(
            "ai.contoh.id/v1/chat/completions",
            client::response().json(serde_json::json!({
                "choices": [{ "message": { "content": "Kami buka jam 8 sampai 17 kak" } }]
            })),
        )
        .with(
            "api.kirim.example.com/v1/messages",
            client::response().json(serde_json::json!({ "success": true, "data": { "id": "wamid.keluar.ai" } })),
        );
    kirim_webhook(&app, "628111222333", "besok buka jam berapa ya", "wamid.ar3").await;
    let keluar = pesan_keluar().await;
    assert_eq!(keluar.len(), 1);
    assert_eq!(keluar[0].isi.as_deref(), Some("Kami buka jam 8 sampai 17 kak"));
    assert_eq!(log_terakhir().await.keputusan, "ai");
    http.assert_sent_count(2);
}

#[laravel::test]
async fn bank_placeholder_gagal_lanjut_ai(app: Application) {
    let (_, u) = seed(&app, true, false).await;
    create!(BankJawaban {
        usaha_id: u.id,
        pemicu: "harga cuci mobil berapa",
        jawaban: "Cuci mobil {{harga_cuci}} kak",
        dibuat_pada: laravel::now(),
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
    let _http = client::fake()
        .with(
            "ai.contoh.id/v1/chat/completions",
            client::response().json(serde_json::json!({
                "choices": [{ "message": { "content": "Harga mulai 50rb kak" } }]
            })),
        )
        .with(
            "api.kirim.example.com/v1/messages",
            client::response().json(serde_json::json!({ "success": true, "data": { "id": "wamid.keluar.ai2" } })),
        );
    kirim_webhook(&app, "628111222333", "harga cuci mobil berapa", "wamid.ar4").await;
    let keluar = pesan_keluar().await;
    assert_eq!(keluar.len(), 1);
    // Template mentah TIDAK terkirim; yang terkirim jawaban AI.
    assert_eq!(keluar[0].isi.as_deref(), Some("Harga mulai 50rb kak"));
    let log = log_terakhir().await;
    assert_eq!(log.keputusan, "ai");
    assert!(log.alasan.contains("placeholder"));
}

#[laravel::test]
async fn jeda_guard_pesan_kedua_dilewati(app: Application) {
    let (_, u) = seed(&app, true, false).await;
    create!(BankJawaban {
        usaha_id: u.id,
        pemicu: "harga cuci mobil berapa",
        jawaban: "Mulai Rp50.000 kak",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let http = fake_kirim();
    kirim_webhook(&app, "628111222333", "harga cuci mobil berapa", "wamid.ar5a").await;
    kirim_webhook(&app, "628111222333", "harga cuci mobil berapa", "wamid.ar5b").await;
    // Pesan kedua kena jeda 20 detik → hanya satu kirim.
    http.assert_sent_count(1);
    assert_eq!(pesan_keluar().await.len(), 1);
    assert_eq!(log_terakhir().await.keputusan, "lewat");
}

#[laravel::test]
async fn sistem_lama_guard(app: Application) {
    seed(&app, true, true).await;
    let http = fake_kirim();
    kirim_webhook(&app, "628111222333", "harga cuci mobil berapa", "wamid.ar6").await;
    http.assert_nothing_sent();
    let log = log_terakhir().await;
    assert_eq!(log.keputusan, "lewat");
    assert!(log.alasan.contains("sistem lama"));
}

#[laravel::test]
async fn auto_reply_mati(app: Application) {
    seed(&app, false, false).await;
    let http = fake_kirim();
    kirim_webhook(&app, "628111222333", "halo kak", "wamid.ar7").await;
    http.assert_nothing_sent();
    assert_eq!(log_terakhir().await.keputusan, "lewat");
}

#[laravel::test]
async fn nomor_nonaktif_dicatat_tidak_dibalas(app: Application) {
    // Nomor dari koneksi mulai NONAKTIF (bawaan migrasi 0031): auto_reply
    // menyala pun pipeline tidak jalan sampai pemilik mengaktifkan nomor.
    let k = create!(KoneksiKirim {
        nomor: NOMOR_TOKO,
        api_key: "kunci-kirim-uji",
        webhook_secret: "secret-uji",
        cakupan: "[]",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let mut n = Nomor::dari_koneksi(&k).await.unwrap();
    assert!(!n.aktif, "nomor baru harus mulai nonaktif");
    let u = Usaha::utama().await.unwrap();
    update!(n {
        usaha_id: Some(u.id),
        auto_reply: true,
    })
    .await
    .unwrap();
    Pengaturan::simpan("nomor_pemilik", PEMILIK).await.unwrap();
    create!(BankJawaban {
        usaha_id: u.id,
        pemicu: "harga cuci mobil berapa",
        jawaban: "Cuci mobil mulai Rp50.000 kak",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();

    let http = fake_kirim();
    // Kata handoff pun tidak memicu apa-apa selama nomor nonaktif.
    kirim_webhook(&app, "628111222333", "bisa nego harga tidak", "wamid.ar9a").await;
    http.assert_nothing_sent();
    assert_eq!(SerahTerima::query().count().await.unwrap(), 0);
    // Tapi pesannya TETAP tercatat di percakapan.
    let p = Percakapan::query().first().await.unwrap().unwrap();
    let masuk = Pesan::query()
        .filter(Pesan::percakapan_id.eq(p.id) & Pesan::arah.eq("masuk"))
        .get()
        .await
        .unwrap();
    assert_eq!(masuk.len(), 1);
    assert!(pesan_keluar().await.is_empty());
    let log = log_terakhir().await;
    assert_eq!(log.keputusan, "lewat");
    assert!(log.alasan.contains("nonaktif"), "alasan: {}", log.alasan);

    // Pemilik mengaktifkan → pesan berikutnya dibalas bank seperti biasa.
    let mut n = Nomor::find(n.id).await.unwrap().unwrap();
    update!(n { aktif: true }).await.unwrap();
    kirim_webhook(&app, "628111222333", "harga cuci mobil berapa", "wamid.ar9b").await;
    let keluar = pesan_keluar().await;
    assert_eq!(keluar.len(), 1);
    assert_eq!(keluar[0].isi.as_deref(), Some("Cuci mobil mulai Rp50.000 kak"));
    assert_eq!(log_terakhir().await.keputusan, "bank");
    http.assert_sent_count(1);
}

#[laravel::test]
async fn jendela_tertutup_tidak_kirim(app: Application) {
    let (_, u) = seed(&app, true, false).await;
    create!(BankJawaban {
        usaha_id: u.id,
        pemicu: "harga cuci mobil berapa",
        jawaban: "Mulai Rp50.000 kak",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    // Pesan "masuk" dibuat 25 jam lalu → jendela sudah tertutup saat diproses.
    let http = fake_kirim();
    let lama = laravel::now().timestamp().as_second() - 25 * 3600;
    app.post("/webhook/kirim")
        .json(serde_json::json!({
            "nomor": NOMOR_TOKO, "secret": "secret-uji",
            "pesan": { "id": "wamid.ar8", "from": "628111222333", "text": { "body": "harga cuci mobil berapa" }, "timestamp": lama }
        }))
        .await
        .assert_ok();
    tunggu_autoreply(0).await;
    http.assert_nothing_sent();
    let log = log_terakhir().await;
    assert_eq!(log.keputusan, "lewat");
    assert!(log.alasan.contains("jendela tertutup"));
}
