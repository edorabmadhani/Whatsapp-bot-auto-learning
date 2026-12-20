use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

use app::models::{KoneksiKirim, Percakapan, Pesan};

async fn siapkan_koneksi() -> KoneksiKirim {
    create!(KoneksiKirim {
        nomor: "6281234567890",
        api_key: "kir_test_a1b2",
        webhook_secret: "rahasia-uji",
        cakupan: "[]",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap()
}

fn data_kirim() -> serde_json::Value {
    serde_json::json!({
        "success": true,
        "data": [{
            "wa_id": "628111222333",
            "name": "Budi",
            "messages": [
                { "id": "wamid.s1", "text": { "body": "Halo dari sinkron" }, "timestamp": 1765000000 },
                { "id": "wamid.s2", "text": { "body": "Pesan kedua" }, "timestamp": 1765000600 }
            ]
        }]
    })
}

#[laravel::test]
async fn sinkron_impor_dan_dedupe(app: Application) {
    let _ = &app;
    let k = siapkan_koneksi().await;
    let _http = client::fake().with(
        "api.kirim.example.com/v1/conversations",
        client::response().json(data_kirim()),
    );
    let baru = app::percakapan::sinkron_koneksi(&k).await.unwrap();
    assert_eq!(baru, 2);
    assert_eq!(Pesan::query().count().await.unwrap(), 2);
    assert_eq!(Percakapan::query().count().await.unwrap(), 1);

    // Panggilan kedua: tidak ada yang baru.
    let baru2 = app::percakapan::sinkron_koneksi(&k).await.unwrap();
    assert_eq!(baru2, 0);
    assert_eq!(Pesan::query().count().await.unwrap(), 2);
}

#[laravel::test]
async fn sinkron_tidak_menggandakan_webhook(app: Application) {
    let k = siapkan_koneksi().await;
    // Pesan yang sama sudah masuk lewat webhook lebih dulu.
    app.post("/webhook/kirim")
        .json(serde_json::json!({
            "nomor": "6281234567890",
            "secret": "rahasia-uji",
            "pesan": { "id": "wamid.s1", "from": "628111222333", "text": { "body": "Halo dari sinkron" }, "timestamp": 1765000000 }
        }))
        .await
        .assert_ok();
    assert_eq!(Pesan::query().count().await.unwrap(), 1);

    let _http = client::fake().with(
        "api.kirim.example.com/v1/conversations",
        client::response().json(data_kirim()),
    );
    let baru = app::percakapan::sinkron_koneksi(&k).await.unwrap();
    assert_eq!(baru, 1); // hanya wamid.s2 yang baru
    assert_eq!(Pesan::query().count().await.unwrap(), 2);
}

#[laravel::test]
async fn perintah_sinkron_jalan(app: Application) {
    siapkan_koneksi().await;
    let _http = client::fake().with(
        "api.kirim.example.com/v1/conversations",
        client::response().json(data_kirim()),
    );
    app.command("kirim:sinkron").await.assert_successful();
    assert_eq!(Pesan::query().count().await.unwrap(), 2);
}
