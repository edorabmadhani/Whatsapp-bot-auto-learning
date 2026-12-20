use laravel::model::create;
use laravel::testing::prelude::*;

use app::models::percakapan::epoch;
use app::models::{KoneksiKirim, Nomor, Percakapan, Pesan, Usaha};

const WAKTU: i64 = 1_765_000_000;

async fn siapkan() -> Nomor {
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

fn payload(secret: &str) -> serde_json::Value {
    serde_json::json!({
        "nomor": "6281234567890",
        "secret": secret,
        "pesan": {
            "id": "wamid.masuk.1",
            "from": "628111222333",
            "nama": "Budi",
            "text": { "body": "Halo, mau tanya harga" },
            "timestamp": WAKTU
        }
    })
}

#[laravel::test]
async fn webhook_simpan_pesan(app: Application) {
    let mut n = siapkan().await;
    let usaha = Usaha::utama().await.unwrap();
    {
        use laravel::model::update;
        update!(n { usaha_id: Some(usaha.id) }).await.unwrap();
    }
    app.post("/webhook/kirim").json(payload("rahasia-uji")).await.assert_ok().assert_json_path("data.baru", true);

    let p = Percakapan::query().get().await.unwrap().into_iter().next().unwrap();
    assert_eq!(p.kontak, "628111222333");
    assert_eq!(p.usaha_id, Some(usaha.id));
    assert_eq!(p.nama_kontak.as_deref(), Some("Budi"));
    assert_eq!(p.status_bot, "aktif");
    assert_eq!(epoch(&p.jendela_kedaluwarsa_pada.unwrap()), WAKTU + 24 * 3600);
    assert_eq!(epoch(&p.terakhir_masuk_pada.unwrap()), WAKTU);

    let pesan = Pesan::query().get().await.unwrap();
    assert_eq!(pesan.len(), 1);
    assert_eq!(pesan[0].arah, "masuk");
    assert_eq!(pesan[0].isi.as_deref(), Some("Halo, mau tanya harga"));
}

#[laravel::test]
async fn secret_salah_401(app: Application) {
    siapkan().await;
    app.post("/webhook/kirim").json(payload("bukan-rahasia")).await.assert_status(401);
    assert_eq!(Pesan::query().count().await.unwrap(), 0);
    assert_eq!(Percakapan::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn secret_header_diterima(app: Application) {
    siapkan().await;
    let mut body = payload("");
    body.as_object_mut().unwrap().remove("secret");
    app.post("/webhook/kirim")
        .header("X-Webhook-Secret", "rahasia-uji")
        .json(body)
        .await
        .assert_ok();
    assert_eq!(Pesan::query().count().await.unwrap(), 1);
}

#[laravel::test]
async fn nomor_tak_dikenal_404(app: Application) {
    siapkan().await;
    let mut body = payload("rahasia-uji");
    body["nomor"] = serde_json::json!("629999999999");
    app.post("/webhook/kirim").json(body).await.assert_status(404);
}

#[laravel::test]
async fn duplikat_tidak_ganda(app: Application) {
    siapkan().await;
    app.post("/webhook/kirim").json(payload("rahasia-uji")).await.assert_ok();
    app.post("/webhook/kirim")
        .json(payload("rahasia-uji"))
        .await
        .assert_ok()
        .assert_json_path("data.baru", false);
    assert_eq!(Pesan::query().count().await.unwrap(), 1);
}

#[laravel::test]
async fn pesan_kedua_memperbarui(app: Application) {
    siapkan().await;
    app.post("/webhook/kirim").json(payload("rahasia-uji")).await.assert_ok();
    let mut body = payload("rahasia-uji");
    body["pesan"]["id"] = serde_json::json!("wamid.masuk.2");
    body["pesan"]["text"]["body"] = serde_json::json!("Masih ada slot besok?");
    body["pesan"]["timestamp"] = serde_json::json!(WAKTU + 600);
    app.post("/webhook/kirim").json(body).await.assert_ok();

    assert_eq!(Percakapan::query().count().await.unwrap(), 1);
    assert_eq!(Pesan::query().count().await.unwrap(), 2);
    let p = Percakapan::query().get().await.unwrap().into_iter().next().unwrap();
    assert_eq!(epoch(&p.terakhir_masuk_pada.unwrap()), WAKTU + 600);
}

#[laravel::test]
async fn webhook_nomor_kedua_koneksi(app: Application) {
    let k = create!(KoneksiKirim {
        nomor: "6281234567890",
        api_key: "kir_test_a1b2",
        webhook_secret: "rahasia-uji",
        cakupan: "[]",
        daftar_nomor: Some(r#"[{"nomor":"6281234567890"},{"nomor":"6282200001111"}]"#.to_owned()),
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    Nomor::sinkron_koneksi(&k).await.unwrap();

    let mut body = payload("rahasia-uji");
    body["nomor"] = serde_json::json!("6282200001111");
    app.post("/webhook/kirim").json(body).await.assert_ok().assert_json_path("data.baru", true);

    let kedua = Nomor::cari("6282200001111", "official").await.unwrap().unwrap();
    let p = Percakapan::query().get().await.unwrap().into_iter().next().unwrap();
    assert_eq!(p.nomor_id, kedua.id);
}
