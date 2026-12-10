use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

use app::models::percakapan::dari_epoch;
use app::models::{Grup, Nomor, Percakapan, Pesan, PesanGrup, User};

const TOKEN: &str = "token-uji-gateway";
const NOMOR_UJI: &str = "6289876543210";
const JID: &str = "120363999888@g.us";

async fn nomor_unofficial() -> Nomor {
    create!(Nomor {
        nomor: NOMOR_UJI,
        jalur: "unofficial",
        status: "connected",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap()
}

async fn grup_uji(nomor_id: u64, direkam: bool) -> Grup {
    create!(Grup {
        nomor_id: nomor_id,
        jid: JID,
        nama: "Grup Uji",
        direkam: direkam,
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap()
}

fn payload_grup(id_eksternal: &str) -> serde_json::Value {
    serde_json::json!({
        "nomor": NOMOR_UJI,
        "pengirim": "628111222333",
        "grup": true,
        "grup_id": JID,
        "nama_grup": "Grup Uji",
        "teks": "halo semua",
        "waktu": laravel::now().timestamp().as_second(),
        "id_eksternal": id_eksternal,
        "nama_kontak": "Budi",
    })
}

#[laravel::test]
async fn pesan_grup_tersimpan_bila_direkam_dan_dedupe(app: Application) {
    let _ = &app;
    let n = nomor_unofficial().await;
    let _g = grup_uji(n.id, true).await;
    app.post("/internal/gateway/pesan")
        .header("x-gateway-token", TOKEN)
        .json(payload_grup("gm-1"))
        .await
        .assert_ok()
        .assert_json_path("data.disimpan", true);
    let pesan = PesanGrup::query().get().await.unwrap();
    assert_eq!(pesan.len(), 1);
    assert_eq!(pesan[0].isi.as_deref(), Some("halo semua"));
    assert_eq!(pesan[0].nama_pengirim.as_deref(), Some("Budi"));
    // Grup tidak membuat percakapan/pesan 1-on-1.
    assert_eq!(Percakapan::query().count().await.unwrap(), 0);
    assert_eq!(Pesan::query().count().await.unwrap(), 0);

    // Duplikat id_eksternal yang sama tidak menggandakan.
    app.post("/internal/gateway/pesan")
        .header("x-gateway-token", TOKEN)
        .json(payload_grup("gm-1"))
        .await
        .assert_ok()
        .assert_json_path("data.disimpan", false);
    assert_eq!(PesanGrup::query().count().await.unwrap(), 1);
}

#[laravel::test]
async fn pesan_grup_dibuang_bila_tidak_direkam_atau_tak_terdaftar(app: Application) {
    let _ = &app;
    let n = nomor_unofficial().await;
    // Belum ada baris grup sama sekali.
    app.post("/internal/gateway/pesan")
        .header("x-gateway-token", TOKEN)
        .json(payload_grup("gm-1"))
        .await
        .assert_ok()
        .assert_json_path("data.disimpan", false);
    // Grup terdaftar tapi direkam=false (opt-in belum dinyalakan).
    let _g = grup_uji(n.id, false).await;
    app.post("/internal/gateway/pesan")
        .header("x-gateway-token", TOKEN)
        .json(payload_grup("gm-2"))
        .await
        .assert_ok()
        .assert_json_path("data.disimpan", false);
    assert_eq!(PesanGrup::query().count().await.unwrap(), 0);
}

fn balasan_grup_gateway() -> serde_json::Value {
    serde_json::json!({
        "success": true,
        "data": [
            { "jid": JID, "nama": "Grup Uji", "peserta": 42 },
            { "jid": "120363111222@g.us", "nama": "Grup Lain", "peserta": 7 }
        ],
        "message": null
    })
}

#[laravel::test]
async fn sinkron_upsert_tidak_mereset_pengaturan(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let n = nomor_unofficial().await;
    let _http = client::fake().with(
        &format!("127.0.0.1:13716/nomor/{NOMOR_UJI}/grup"),
        client::response().json(balasan_grup_gateway()),
    );
    app.post("/api/grup/sinkron")
        .acting_as(&user)
        .json(serde_json::json!({ "nomor_id": n.id }))
        .await
        .assert_ok()
        .assert_json_path("data.disinkronkan", 2);
    let grups = Grup::query().order_by(Grup::id.asc()).get().await.unwrap();
    assert_eq!(grups.len(), 2);
    assert_eq!(grups[0].direkam, false);

    // Pemilik menyalakan rekaman + jadwal, lalu sinkron ulang.
    app.patch(&format!("/api/grup/{}", grups[0].id))
        .acting_as(&user)
        .json(serde_json::json!({ "direkam": true, "jam_terbit": "06:00" }))
        .await
        .assert_ok()
        .assert_json_path("data.direkam", true)
        .assert_json_path("data.jam_terbit", "06:00");
    app.post("/api/grup/sinkron")
        .acting_as(&user)
        .json(serde_json::json!({ "nomor_id": n.id }))
        .await
        .assert_ok();
    assert_eq!(Grup::query().count().await.unwrap(), 2);
    let segar = Grup::find(grups[0].id).await.unwrap().unwrap();
    assert_eq!(segar.direkam, true);
    assert_eq!(segar.jam_terbit.as_deref(), Some("06:00"));

    // jam_terbit tidak valid → 422.
    app.patch(&format!("/api/grup/{}", grups[0].id))
        .acting_as(&user)
        .json(serde_json::json!({ "jam_terbit": "25:99" }))
        .await
        .assert_status(422);
}

#[laravel::test]
async fn sinkron_nomor_official_422(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let n = create!(Nomor {
        nomor: "6281234567890",
        jalur: "official",
        status: "terhubung",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let http = client::fake();
    app.post("/api/grup/sinkron")
        .acting_as(&user)
        .json(serde_json::json!({ "nomor_id": n.id }))
        .await
        .assert_status(422);
    http.assert_nothing_sent();
}

#[laravel::test]
async fn daftar_grup_dan_pesan_tersimpan_terbaca(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let n = nomor_unofficial().await;
    let g = grup_uji(n.id, true).await;
    let sekarang = laravel::now().timestamp().as_second();
    create!(PesanGrup {
        grup_id: g.id,
        pengirim: "628111222333",
        nama_pengirim: Some("Budi"),
        isi: Some("pesan tersimpan"),
        id_eksternal: Some("gm-x"),
        waktu: dari_epoch(sekarang),
    })
    .await
    .unwrap();
    app.get("/api/grup")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.total", 1)
        .assert_json_path("data.items.0.nama", "Grup Uji")
        .assert_json_path("data.items.0.jumlah_pesan", 1);
    app.get(&format!("/api/grup/{}/pesan", g.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.total", 1)
        .assert_json_path("data.items.0.isi", "pesan tersimpan");
}

#[laravel::test]
async fn api_grup_butuh_login(app: Application) {
    let _ = &app;
    app.get("/api/grup").await.assert_status(401);
    app.post("/api/grup/sinkron")
        .json(serde_json::json!({ "nomor_id": 1 }))
        .await
        .assert_status(401);
    app.patch("/api/grup/1")
        .json(serde_json::json!({ "direkam": true }))
        .await
        .assert_status(401);
    app.get("/api/grup/1/pesan").await.assert_status(401);
}
