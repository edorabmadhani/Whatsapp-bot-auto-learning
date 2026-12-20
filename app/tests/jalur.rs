use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

use app::jalur::{GalatKirimPesan, kirim_pesan, kirim_template};
use app::models::{KoneksiKirim, Nomor, TemplatePesan, Usaha};

async fn nomor_official() -> Nomor {
    let k = create!(KoneksiKirim {
        nomor: "6281234567890",
        api_key: "kir_test_a1b2",
        webhook_secret: "rahasia-uji",
        cakupan: "[]",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    Nomor::dari_koneksi(&k).await.unwrap()
}

async fn nomor_unofficial() -> Nomor {
    create!(Nomor {
        nomor: "6289876543210",
        jalur: "unofficial",
        status: "belum-terhubung",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap()
}

#[laravel::test]
async fn kirim_teks_official(app: Application) {
    let _ = &app;
    let n = nomor_official().await;
    let http = client::fake().with(
        "api.kirim.example.com/v1/messages",
        client::response().json(serde_json::json!({"success":true,"data":{"id":"wamid.1"}})),
    );
    let id = kirim_pesan(&n, "628111222333", "Halo", true, "idem-uji-1").await.unwrap();
    assert_eq!(id, "wamid.1");
    http.assert_sent(|req| {
        // Catatan: fake menyamarkan nilai Authorization pada rekaman di luar
        // konteks request panel; assert nilai persis ada di tests/kirim.rs.
        req.header("idempotency-key") == Some("idem-uji-1")
            && req.header("authorization").map(|v| v.starts_with("Bearer ")).unwrap_or(false)
    });
    http.assert_sent(|req| {
        let body: serde_json::Value = req.json().unwrap();
        body["to"] == "628111222333" && body["text"]["body"] == "Halo" && body["type"] == "text"
    });
    http.assert_sent_count(1);
}

#[laravel::test]
async fn kirim_gagal_tidak_di_retry(app: Application) {
    let _ = &app;
    let n = nomor_official().await;
    let http = client::fake().with("api.kirim.example.com/v1/messages", 500);
    let hasil = kirim_pesan(&n, "628111222333", "Halo", true, "idem-uji-2").await;
    assert!(hasil.is_err());
    http.assert_sent_count(1);
}

#[laravel::test]
async fn jendela_tutup_ditolak(app: Application) {
    let _ = &app;
    let n = nomor_official().await;
    let http = client::fake().with(
        "api.kirim.example.com/v1/messages",
        client::response().json(serde_json::json!({"success":true,"data":{"id":"wamid.x"}})),
    );
    let hasil = kirim_pesan(&n, "628111222333", "Halo", false, "idem-uji-3").await;
    assert!(matches!(hasil, Err(GalatKirimPesan::JendelaTutup)));
    http.assert_nothing_sent();
}

#[laravel::test]
async fn unofficial_lewat_gateway(app: Application) {
    let _ = &app;
    let n = nomor_unofficial().await;
    let http = client::fake().with(
        "127.0.0.1:13716/nomor/6289876543210/kirim",
        client::response().json(serde_json::json!({"success":true,"data":{"id":"wa.1"},"message":null})),
    );
    let id = kirim_pesan(&n, "628111222333", "Halo", true, "idem-uji-4").await.unwrap();
    assert_eq!(id, "wa.1");
    http.assert_sent(|req| {
        req.header("x-gateway-token") == Some("token-uji-gateway")
    });
    http.assert_sent(|req| {
        let body: serde_json::Value = req.json().unwrap();
        body["tujuan"] == "628111222333" && body["isi"] == "Halo" && body["idempotency_key"] == "idem-uji-4"
    });
    http.assert_sent_count(1);
}

#[laravel::test]
async fn unofficial_gateway_mati(app: Application) {
    let _ = &app;
    let n = nomor_unofficial().await;
    let http = client::fake().with("127.0.0.1:13716/nomor/6289876543210/kirim", 500);
    let hasil = kirim_pesan(&n, "628111222333", "Halo", true, "idem-uji-6").await;
    match hasil {
        Err(e) => assert!(e.pesan().contains("tidak bisa dihubungi"), "pesan: {}", e.pesan()),
        Ok(_) => panic!("gateway mati tidak boleh terkirim"),
    }
    http.assert_sent_count(1);
}

#[laravel::test]
async fn kirim_template_tanpa_jendela(app: Application) {
    let _ = &app;
    let n = nomor_official().await;
    let usaha = Usaha::utama().await.unwrap();
    let t = create!(TemplatePesan {
        usaha_id: usaha.id,
        nama: "sapa_kembali",
        bahasa: "id",
        isi: "Halo {{1}}",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let http = client::fake().with(
        "api.kirim.example.com/v1/messages",
        client::response().json(serde_json::json!({"success":true,"data":{"id":"wamid.t1"}})),
    );
    let id = kirim_template(&n, "628111222333", &t, &["Budi".to_owned()], "idem-uji-5").await.unwrap();
    assert_eq!(id, "wamid.t1");
    http.assert_sent(|req| {
        let body: serde_json::Value = req.json().unwrap();
        body["type"] == "template"
            && body["template"]["name"] == "sapa_kembali"
            && body["template"]["language"]["code"] == "id"
            && body["template"]["components"][0]["parameters"][0]["text"] == "Budi"
    });
}
