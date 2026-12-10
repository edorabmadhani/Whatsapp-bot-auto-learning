use laravel::http::client;
use laravel::model::{create, update};
use laravel::testing::prelude::*;

use app::models::percakapan::dari_epoch;
use app::models::{KoneksiKirim, Nomor, Percakapan, Pesan, TemplatePesan, Usaha, User};

async fn koneksi(nomor: &str, secret: &str) -> Nomor {
    let k = create!(KoneksiKirim {
        nomor: nomor,
        api_key: "kir_test_a1b2",
        webhook_secret: secret,
        cakupan: "[]",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    Nomor::dari_koneksi(&k).await.unwrap()
}

async fn masuk(app: &Application, nomor_tujuan: &str, secret: &str, dari: &str, teks: &str, id: &str) {
    let sekarang = laravel::now().timestamp().as_second();
    app.post("/webhook/kirim")
        .json(serde_json::json!({
            "nomor": nomor_tujuan,
            "secret": secret,
            "pesan": { "id": id, "from": dari, "text": { "body": teks }, "timestamp": sekarang }
        }))
        .await
        .assert_ok();
}

async fn seed_dua(app: &Application) -> (Nomor, Nomor) {
    let n1 = koneksi("6281234567890", "rahasia-satu").await;
    let n2 = koneksi("6281234567891", "rahasia-dua").await;
    masuk(app, "6281234567890", "rahasia-satu", "628111222333", "Halo dari Budi", "wamid.p1").await;
    masuk(app, "6281234567891", "rahasia-dua", "628444555666", "Halo dari Sari", "wamid.p2").await;
    (n1, n2)
}

#[laravel::test]
async fn daftar_dan_filter(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let (n1, _n2) = seed_dua(&app).await;
    let usaha = Usaha::utama().await.unwrap();
    let mut n1m = Nomor::find(n1.id).await.unwrap().unwrap();
    update!(n1m { usaha_id: Some(usaha.id) }).await.unwrap();
    // Snapshot usaha di percakapan lama tidak berubah; buat satu percakapan baru untuk n1.
    masuk(&app, "6281234567890", "rahasia-satu", "628777888999", "Kontak usaha", "wamid.p3").await;

    app.get("/api/percakapan").acting_as(&user).await.assert_ok().assert_json_path("data.total", 3);
    app.get(&format!("/api/percakapan?nomor_id={}", n1.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.total", 2);
    app.get(&format!("/api/percakapan?usaha_id={}", usaha.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.total", 1);
    app.get("/api/percakapan?cari=628444")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.total", 1)
        .assert_json_path("data.items.0.kontak", "628444555666")
        .assert_json_path("data.items.0.jendela_terbuka", true);

    app.get("/api/percakapan").await.assert_status(401);
}

#[laravel::test]
async fn utas_menaik(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    seed_dua(&app).await;
    masuk(&app, "6281234567890", "rahasia-satu", "628111222333", "Pesan susulan", "wamid.p1b").await;
    let p = Percakapan::query()
        .filter(Percakapan::kontak.eq("628111222333"))
        .first()
        .await
        .unwrap()
        .unwrap();
    app.get(&format!("/api/percakapan/{}", p.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.pesan.0.isi", "Halo dari Budi")
        .assert_json_path("data.pesan.1.isi", "Pesan susulan");
}

#[laravel::test]
async fn balas_dalam_jendela(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    seed_dua(&app).await;
    let p = Percakapan::query()
        .filter(Percakapan::kontak.eq("628111222333"))
        .first()
        .await
        .unwrap()
        .unwrap();
    let http = client::fake().with(
        "api.kirim.ozolab.id/v1/messages",
        client::response().json(serde_json::json!({"success":true,"data":{"id":"wamid.keluar.1"}})),
    );
    app.post(&format!("/api/percakapan/{}/balas", p.id))
        .acting_as(&user)
        .json(serde_json::json!({ "isi": "Siap, ditunggu ya" }))
        .await
        .assert_ok()
        .assert_json_path("data.pesan.1.arah", "keluar")
        .assert_json_path("data.pesan.1.isi", "Siap, ditunggu ya");
    http.assert_sent(|req| req.header("idempotency-key").map(|v| !v.is_empty()).unwrap_or(false));
    let keluar = Pesan::query()
        .filter(Pesan::arah.eq("keluar"))
        .get()
        .await
        .unwrap();
    assert_eq!(keluar.len(), 1);
    assert_eq!(keluar[0].id_eksternal.as_deref(), Some("wamid.keluar.1"));
}

#[laravel::test]
async fn balas_luar_jendela_422(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    seed_dua(&app).await;
    let mut p = Percakapan::query()
        .filter(Percakapan::kontak.eq("628111222333"))
        .first()
        .await
        .unwrap()
        .unwrap();
    update!(p { jendela_kedaluwarsa_pada: Some(dari_epoch(1_000_000)) }).await.unwrap();
    let http = client::fake().with(
        "api.kirim.ozolab.id/v1/messages",
        client::response().json(serde_json::json!({"success":true,"data":{"id":"wamid.x"}})),
    );
    app.post(&format!("/api/percakapan/{}/balas", p.id))
        .acting_as(&user)
        .json(serde_json::json!({ "isi": "Halo lagi" }))
        .await
        .assert_status(422)
        .assert_json_path("message", "Di luar jendela 24 jam — gunakan template");
    http.assert_nothing_sent();
}

#[laravel::test]
async fn balas_template_luar_jendela(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    seed_dua(&app).await;
    let mut p = Percakapan::query()
        .filter(Percakapan::kontak.eq("628111222333"))
        .first()
        .await
        .unwrap()
        .unwrap();
    update!(p { jendela_kedaluwarsa_pada: Some(dari_epoch(1_000_000)) }).await.unwrap();
    let usaha = Usaha::utama().await.unwrap();
    let t = create!(TemplatePesan {
        usaha_id: usaha.id,
        nama: "sapa_kembali",
        bahasa: "id",
        isi: "Halo {{1}}, kami kembali.",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let _http = client::fake().with(
        "api.kirim.ozolab.id/v1/messages",
        client::response().json(serde_json::json!({"success":true,"data":{"id":"wamid.keluar.t"}})),
    );
    app.post(&format!("/api/percakapan/{}/balas-template", p.id))
        .acting_as(&user)
        .json(serde_json::json!({ "template_id": t.id, "parameter": ["Budi"] }))
        .await
        .assert_ok();
    let keluar = Pesan::query().filter(Pesan::arah.eq("keluar")).get().await.unwrap();
    assert_eq!(keluar.len(), 1);
    assert_eq!(keluar[0].isi.as_deref(), Some("Halo Budi, kami kembali."));
}

#[laravel::test]
async fn kirim_gagal_tidak_tersimpan(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    seed_dua(&app).await;
    let p = Percakapan::query()
        .filter(Percakapan::kontak.eq("628111222333"))
        .first()
        .await
        .unwrap()
        .unwrap();
    let _http = client::fake().with("api.kirim.ozolab.id/v1/messages", 500);
    app.post(&format!("/api/percakapan/{}/balas", p.id))
        .acting_as(&user)
        .json(serde_json::json!({ "isi": "Halo" }))
        .await
        .assert_status(502);
    assert_eq!(Pesan::query().filter(Pesan::arah.eq("keluar")).count().await.unwrap(), 0);
}
