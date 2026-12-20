//! Workspace Kirim multi-nomor: kirim keluar memakai `from` =
//! phone_number_id nomor, sinkron mengarahkan percakapan per nomor, dan
//! `kirim:sinkron` mendeteksi nomor yang ditambahkan belakangan.

use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

use app::jalur::kirim_pesan;
use app::models::{KoneksiKirim, Nomor, Percakapan, Pesan};

const NOMOR_A: &str = "6281234567890";
const NOMOR_B: &str = "6282200001111";

fn me(phones: serde_json::Value) -> serde_json::Value {
    serde_json::json!({"success":true,"data":{
        "phone":{"phone_number_id":"111","display_phone_number":"+62 812-3456-7890"},
        "phones": phones,
        "scopes":["send","read"]}})
}

fn me_dua() -> serde_json::Value {
    me(serde_json::json!([
        {"phone_number_id":"111","display_phone_number":"+62 812-3456-7890"},
        {"phone_number_id":"222","display_phone_number":"+62 822-0000-1111"}
    ]))
}

const DAFTAR_DUA: &str =
    r#"[{"nomor":"6281234567890","phone_number_id":"111"},{"nomor":"6282200001111","phone_number_id":"222"}]"#;

async fn koneksi(daftar: Option<&str>) -> KoneksiKirim {
    let k = create!(KoneksiKirim {
        nomor: NOMOR_A,
        api_key: "kir_test_a1b2",
        webhook_secret: "rahasia-uji",
        cakupan: "[]",
        daftar_nomor: daftar.map(str::to_owned),
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    Nomor::sinkron_koneksi(&k).await.unwrap();
    k
}

async fn official(nomor: &str) -> Nomor {
    Nomor::cari(nomor, "official").await.unwrap().expect("nomor official terdaftar")
}

#[laravel::test]
async fn kirim_dari_nomor_kedua_memakai_from(app: Application) {
    let _ = &app;
    koneksi(Some(DAFTAR_DUA)).await;
    let http = client::fake().with(
        "api.kirim.example.com/v1/messages",
        client::response().json(serde_json::json!({"success":true,"data":{"id":"msg-1"}})),
    );
    kirim_pesan(&official(NOMOR_B).await, "628111222333", "Halo", true, "idem-b").await.unwrap();
    kirim_pesan(&official(NOMOR_A).await, "628111222333", "Halo", true, "idem-a").await.unwrap();
    http.assert_sent(|req| {
        let body: serde_json::Value = req.json().unwrap();
        body["from"] == "222" && body["to"] == "628111222333"
    });
    http.assert_sent(|req| {
        let body: serde_json::Value = req.json().unwrap();
        body["from"] == "111"
    });
}

#[laravel::test]
async fn koneksi_lama_tanpa_daftar_tidak_mengirim_from(app: Application) {
    let _ = &app;
    koneksi(None).await;
    let http = client::fake().with(
        "api.kirim.example.com/v1/messages",
        client::response().json(serde_json::json!({"success":true,"data":{"id":"msg-1"}})),
    );
    kirim_pesan(&official(NOMOR_A).await, "628111222333", "Halo", true, "idem-a").await.unwrap();
    http.assert_sent(|req| {
        let body: serde_json::Value = req.json().unwrap();
        body.get("from").is_none()
    });
}

#[laravel::test]
async fn sinkron_percakapan_diarahkan_per_nomor(app: Application) {
    let _ = &app;
    let k = koneksi(Some(DAFTAR_DUA)).await;
    let data = serde_json::json!({"success":true,"data":[
        {"wa_id":"628111000001","phone_number_id":"111",
         "messages":[{"id":"wamid.a1","text":{"body":"ke A"},"timestamp":1765000000}]},
        {"wa_id":"628111000002","phone_number_id":"222",
         "messages":[{"id":"wamid.b1","text":{"body":"ke B"},"timestamp":1765000000}]},
        {"wa_id":"628111000003","phone_number_id":"999",
         "messages":[{"id":"wamid.x1","text":{"body":"nomor belum dikenal"},"timestamp":1765000000}]}
    ]});
    let _http = client::fake().with("api.kirim.example.com/v1/conversations", client::response().json(data));

    assert_eq!(app::percakapan::sinkron_koneksi(&k).await.unwrap(), 2);
    assert_eq!(Pesan::query().count().await.unwrap(), 2);
    let ke = |kontak: &'static str| async move {
        Percakapan::query()
            .filter(Percakapan::kontak.eq(kontak))
            .first()
            .await
            .unwrap()
            .unwrap()
            .nomor_id
    };
    assert_eq!(ke("628111000001").await, official(NOMOR_A).await.id);
    assert_eq!(ke("628111000002").await, official(NOMOR_B).await.id);
}

#[laravel::test]
async fn sinkron_mendeteksi_nomor_yang_ditambahkan_belakangan(app: Application) {
    // Koneksi sudah punya daftar (1 nomor) — dulu sinkron tidak membaca /me lagi.
    koneksi(Some(r#"[{"nomor":"6281234567890","phone_number_id":"111"}]"#)).await;
    assert_eq!(Nomor::query().count().await.unwrap(), 1);

    let _http = client::fake()
        .with("api.kirim.example.com/v1/me", client::response().json(me_dua()))
        .with("api.kirim.example.com/v1/conversations", client::response().json(serde_json::json!({"data":[]})));
    app.command("kirim:sinkron").await.assert_successful();

    let b = official(NOMOR_B).await;
    assert_eq!(b.status, "terhubung");
    assert!(!b.aktif, "nomor baru mulai nonaktif");
    let k = KoneksiKirim::query().first().await.unwrap().unwrap();
    assert_eq!(k.phone_number_id_untuk(NOMOR_B).as_deref(), Some("222"));
}

#[laravel::test]
async fn webhook_bertanda_ke_nomor_kedua(app: Application) {
    koneksi(Some(DAFTAR_DUA)).await;
    let badan = serde_json::json!({
        "id": "evt-1",
        "event": "message.received",
        "data": {"message": {
            "id": "3c9f1e27", "channel": "whatsapp", "direction": "inbound",
            "from": "628111000002", "to": NOMOR_B, "type": "text",
            "text": {"body": "halo nomor B"}, "timestamp": "2026-12-15T08:10:02.000Z"
        }}
    })
    .to_string();
    let ts = laravel::now().timestamp().as_second().to_string();
    app.post("/webhook/kirim")
        .header("content-type", "application/json")
        .header("X-Kirim-Timestamp", &ts)
        .header("X-Kirim-Signature", app::kirim::tanda_tangan_webhook("rahasia-uji", &ts, badan.as_bytes()))
        .body(badan)
        .await
        .assert_ok();
    let p = Percakapan::query().first().await.unwrap().unwrap();
    assert_eq!(p.nomor_id, official(NOMOR_B).await.id);
}
