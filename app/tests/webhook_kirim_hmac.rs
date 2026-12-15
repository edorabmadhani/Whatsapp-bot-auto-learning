//! Webhook asli Kirim: ditandatangani `X-Kirim-Signature` =
//! `sha256=<HMAC-SHA256 hex dari "<X-Kirim-Timestamp>.<badan mentah>">`,
//! kunci = rahasia webhook yang dibuat Kirim (ditempel pemilik di panel).

use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

use app::kirim::{hmac_sha256_hex, tanda_tangan_webhook};
use app::models::{KoneksiKirim, Nomor, Pesan, User};

const RAHASIA_KIRIM: &str = "whsec_dari_dashboard_kirim_123456";

async fn koneksi(secret: &str) -> KoneksiKirim {
    let k = create!(KoneksiKirim {
        nomor: "6285110504778",
        api_key: "kir_test_a1b2",
        webhook_secret: secret,
        cakupan: "[]",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    Nomor::dari_koneksi(&k).await.unwrap();
    k
}

fn kejadian(event: &str, to: &str) -> String {
    serde_json::json!({
        "id": "evt-1",
        "event": event,
        "created_at": "2026-12-15T08:10:03.120Z",
        "workspace_id": "ws-1",
        "data": {"message": {
            "id": "3c9f1e27-5a4b-4c8d-a0e2-91f7d6b3c845",
            "channel": "whatsapp",
            "wamid": "wamid.HBgN",
            "direction": "inbound",
            "from": "628111222333",
            "to": to,
            "type": "text",
            "text": {"body": "Masih buka, kak?"},
            "status": "received",
            "timestamp": "2026-12-15T08:10:02.000Z"
        }}
    })
    .to_string()
}

fn sekarang() -> i64 {
    laravel::now().timestamp().as_second()
}

#[test]
fn hmac_sesuai_rfc4231() {
    // RFC 4231 test case 2.
    assert_eq!(
        hmac_sha256_hex(b"Jefe", b"what do ya want for nothing?"),
        "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
    );
    // RFC 4231 test case 6: kunci lebih panjang dari satu blok.
    assert_eq!(
        hmac_sha256_hex(&[0xaa; 131], b"Test Using Larger Than Block-Size Key - Hash Key First"),
        "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
    );
}

#[laravel::test]
async fn tanda_tangan_benar_diterima(app: Application) {
    koneksi(RAHASIA_KIRIM).await;
    let badan = kejadian("message.received", "6285110504778");
    let ts = sekarang().to_string();
    app.post("/webhook/kirim")
        .header("content-type", "application/json")
        .header("X-Kirim-Timestamp", &ts)
        .header("X-Kirim-Signature", tanda_tangan_webhook(RAHASIA_KIRIM, &ts, badan.as_bytes()))
        .header("X-Kirim-Event", "message.received")
        .body(badan)
        .await
        .assert_ok();
    assert_eq!(Pesan::query().count().await.unwrap(), 1);
}

#[laravel::test]
async fn tanda_tangan_salah_401(app: Application) {
    koneksi(RAHASIA_KIRIM).await;
    let badan = kejadian("message.received", "6285110504778");
    let ts = sekarang().to_string();
    app.post("/webhook/kirim")
        .header("content-type", "application/json")
        .header("X-Kirim-Timestamp", &ts)
        .header("X-Kirim-Signature", tanda_tangan_webhook("rahasia-lain", &ts, badan.as_bytes()))
        .body(badan)
        .await
        .assert_status(401);
    assert_eq!(Pesan::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn badan_diubah_401(app: Application) {
    koneksi(RAHASIA_KIRIM).await;
    let asli = kejadian("message.received", "6285110504778");
    let ts = sekarang().to_string();
    let tanda = tanda_tangan_webhook(RAHASIA_KIRIM, &ts, asli.as_bytes());
    app.post("/webhook/kirim")
        .header("content-type", "application/json")
        .header("X-Kirim-Timestamp", &ts)
        .header("X-Kirim-Signature", tanda)
        .body(asli.replace("Masih buka", "Transfer ke"))
        .await
        .assert_status(401);
}

#[laravel::test]
async fn stempel_kedaluwarsa_401(app: Application) {
    koneksi(RAHASIA_KIRIM).await;
    let badan = kejadian("message.received", "6285110504778");
    let ts = (sekarang() - 301).to_string();
    app.post("/webhook/kirim")
        .header("content-type", "application/json")
        .header("X-Kirim-Timestamp", &ts)
        .header("X-Kirim-Signature", tanda_tangan_webhook(RAHASIA_KIRIM, &ts, badan.as_bytes()))
        .body(badan)
        .await
        .assert_status(401);
}

#[laravel::test]
async fn kejadian_test_dan_status_dijawab_200_tanpa_simpan(app: Application) {
    koneksi(RAHASIA_KIRIM).await;
    for event in ["test", "message.status"] {
        let badan = serde_json::json!({"id":"evt-t","event":event,"data":{}}).to_string();
        let ts = sekarang().to_string();
        app.post("/webhook/kirim")
            .header("content-type", "application/json")
            .header("X-Kirim-Timestamp", &ts)
            .header("X-Kirim-Signature", tanda_tangan_webhook(RAHASIA_KIRIM, &ts, badan.as_bytes()))
            .body(badan)
            .await
            .assert_ok();
    }
    assert_eq!(Pesan::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn rahasia_webhook_ditempel_lewat_panel(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let k = koneksi("acak-buatan-ultiwa").await;
    let _http = client::fake();

    app.patch(format!("/api/kirim/{}", k.id))
        .acting_as(&user)
        .json(serde_json::json!({ "webhook_secret": RAHASIA_KIRIM }))
        .await
        .assert_ok()
        .assert_json_path("data.webhook_secret", "****3456");

    let badan = kejadian("message.received", "6285110504778");
    let ts = sekarang().to_string();
    app.post("/webhook/kirim")
        .header("content-type", "application/json")
        .header("X-Kirim-Timestamp", &ts)
        .header("X-Kirim-Signature", tanda_tangan_webhook(RAHASIA_KIRIM, &ts, badan.as_bytes()))
        .body(badan)
        .await
        .assert_ok();
    assert_eq!(Pesan::query().count().await.unwrap(), 1);

    let body = format!("{:?}", app.get("/api/kirim").acting_as(&user).await);
    assert!(!body.contains(RAHASIA_KIRIM), "rahasia webhook bocor di GET /api/kirim");
}

#[laravel::test]
async fn rahasia_webhook_kosong_ditolak(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let k = koneksi(RAHASIA_KIRIM).await;
    app.patch(format!("/api/kirim/{}", k.id))
        .acting_as(&user)
        .json(serde_json::json!({ "webhook_secret": "  " }))
        .await
        .assert_status(422);
}

#[laravel::test]
async fn tanpa_login_tidak_bisa_ubah_rahasia(app: Application) {
    let k = koneksi(RAHASIA_KIRIM).await;
    app.patch(format!("/api/kirim/{}", k.id))
        .json(serde_json::json!({ "webhook_secret": "punya-penyerang-123456" }))
        .await
        .assert_status(401);
}
