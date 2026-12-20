//! Chat ke satu nomor tidak boleh dibalas dari nomor lain. Tidak ada jalan
//! yang jatuh ke nomor bawaan koneksi saat nomor tujuan tidak pasti, dan
//! nomor yang terdaftar di dua jalur hanya dibalas jalur official.

use laravel::http::client;
use laravel::model::{create, update};
use laravel::testing::prelude::*;

use app::jalur::{PesanMasuk, kirim_pesan};
use app::models::{KoneksiKirim, LogAutoreply, Nomor, Percakapan, Pesan};

const A: &str = "6281234567890";
const B: &str = "6282200001111";

async fn koneksi(daftar: &str) -> KoneksiKirim {
    let k = create!(KoneksiKirim {
        nomor: A,
        api_key: "kir_test_a1b2",
        webhook_secret: "rahasia-uji",
        cakupan: "[]",
        daftar_nomor: Some(daftar.to_owned()),
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    Nomor::sinkron_koneksi(&k).await.unwrap();
    k
}

fn daftar_dua() -> String {
    format!(r#"[{{"nomor":"{A}","phone_number_id":"111"}},{{"nomor":"{B}","phone_number_id":"222"}}]"#)
}

async fn official(nomor: &str) -> Nomor {
    Nomor::cari(nomor, "official").await.unwrap().unwrap()
}

fn fake_kirim() -> laravel::http::client::HttpFake {
    client::fake().with(
        "api.kirim.example.com/v1/messages",
        client::response().json(serde_json::json!({"success":true,"data":{"id":"keluar-1"}})),
    )
}

#[laravel::test]
async fn webhook_lama_nomor_tak_cocok_tidak_jatuh_ke_nomor_bawaan(app: Application) {
    let k = koneksi(&format!(r#"[{{"nomor":"{A}","phone_number_id":"111"}}]"#)).await;
    // Baris nomor B masih tertaut koneksi, tapi B tidak ada di daftar koneksi.
    create!(Nomor {
        nomor: B,
        jalur: "official",
        koneksi_kirim_id: Some(k.id),
        status: "terhubung",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();

    app.post("/webhook/kirim")
        .json(serde_json::json!({
            "nomor": B,
            "secret": "rahasia-uji",
            "pesan": {"id":"w1","from":"628111000001","text":{"body":"ke B"},"timestamp":1765000000}
        }))
        .await
        .assert_status(404);
    assert_eq!(Percakapan::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn nomor_kedua_tanpa_phone_number_id_tidak_dikirim_dari_nomor_bawaan(app: Application) {
    let _ = &app;
    koneksi(&format!(r#"[{{"nomor":"{A}","phone_number_id":"111"}},{{"nomor":"{B}"}}]"#)).await;
    let http = fake_kirim();

    let hasil = kirim_pesan(&official(B).await, "628111000001", "halo", true, "idem-b").await;
    assert!(hasil.is_err(), "nomor kedua tanpa phone_number_id harus ditolak");
    http.assert_sent_count(0);

    // Nomor utama tanpa `from` tetap boleh: Kirim memakai nomor bawaan = nomor utama.
    kirim_pesan(&official(A).await, "628111000001", "halo", true, "idem-a").await.unwrap();
    http.assert_sent_count(1);
}

#[laravel::test]
async fn sinkron_multi_nomor_percakapan_tanpa_phone_number_id_dilewati(app: Application) {
    let _ = &app;
    let k = koneksi(&daftar_dua()).await;
    let data = serde_json::json!({"data":[
        {"wa_id":"628111000009","messages":[{"id":"w9","text":{"body":"tanpa pnid"},"timestamp":1765000000}]},
        {"wa_id":"628111000002","phone_number_id":"222",
         "messages":[{"id":"w2","text":{"body":"ke B"},"timestamp":1765000000}]}
    ]});
    let _http = client::fake().with("api.kirim.example.com/v1/conversations", client::response().json(data));

    assert_eq!(app::percakapan::sinkron_koneksi(&k).await.unwrap(), 1);
    let p = Percakapan::query().first().await.unwrap().unwrap();
    assert_eq!(p.kontak, "628111000002");
    assert_eq!(p.nomor_id, official(B).await.id);
}

#[laravel::test]
async fn sinkron_satu_nomor_tanpa_phone_number_id_tetap_diimpor(app: Application) {
    let _ = &app;
    let k = koneksi(&format!(r#"[{{"nomor":"{A}","phone_number_id":"111"}}]"#)).await;
    let data = serde_json::json!({"data":[
        {"wa_id":"628111000009","messages":[{"id":"w9","text":{"body":"halo"},"timestamp":1765000000}]}
    ]});
    let _http = client::fake().with("api.kirim.example.com/v1/conversations", client::response().json(data));
    assert_eq!(app::percakapan::sinkron_koneksi(&k).await.unwrap(), 1);
}

async fn nyalakan(n: &Nomor) -> Nomor {
    let mut n = Nomor::find(n.id).await.unwrap().unwrap();
    update!(n { aktif: true, auto_reply: true }).await.unwrap();
    n
}

#[laravel::test]
async fn nomor_terdaftar_ganda_hanya_official_yang_membalas(app: Application) {
    let _ = &app;
    koneksi(&format!(r#"[{{"nomor":"{A}","phone_number_id":"111"}}]"#)).await;
    nyalakan(&official(A).await).await;
    let baileys = create!(Nomor {
        nomor: A,
        jalur: "unofficial",
        status: "connected",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let baileys = nyalakan(&baileys).await;

    let _http = client::fake();
    let masuk = PesanMasuk {
        nomor_id: baileys.id,
        pengirim: "628111000001".into(),
        grup: false,
        grup_id: None,
        teks: Some("halo".into()),
        media: None,
        waktu: laravel::now().timestamp().as_second(),
    };
    assert!(app::percakapan::proses_masuk_baru(&baileys, &masuk, Some("baileys-1"), None).await.unwrap());

    let log = LogAutoreply::query().order_by(LogAutoreply::id.desc()).first().await.unwrap().unwrap();
    assert_eq!(log.keputusan, "lewat");
    assert!(log.alasan.contains("official"), "alasan: {}", log.alasan);
    assert_eq!(Pesan::query().filter(Pesan::arah.eq("keluar")).count().await.unwrap(), 0);
}

#[laravel::test]
async fn baileys_tetap_membalas_bila_official_nonaktif(app: Application) {
    let _ = &app;
    koneksi(&format!(r#"[{{"nomor":"{A}","phone_number_id":"111"}}]"#)).await;
    // Official dibiarkan nonaktif (bawaan nomor baru).
    let baileys = create!(Nomor {
        nomor: A,
        jalur: "unofficial",
        status: "connected",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let baileys = nyalakan(&baileys).await;

    let _http = client::fake();
    let masuk = PesanMasuk {
        nomor_id: baileys.id,
        pengirim: "628111000001".into(),
        grup: false,
        grup_id: None,
        teks: Some("halo".into()),
        media: None,
        waktu: laravel::now().timestamp().as_second(),
    };
    app::percakapan::proses_masuk_baru(&baileys, &masuk, Some("baileys-2"), None).await.unwrap();

    let log = LogAutoreply::query().order_by(LogAutoreply::id.desc()).first().await.unwrap().unwrap();
    assert!(!log.alasan.contains("official"), "alasan: {}", log.alasan);
}
