use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

use app::models::{LogError, Nomor, Percakapan, Pesan, User};

const TOKEN: &str = "token-uji-gateway";
const NOMOR_UJI: &str = "6289876543210";

async fn nomor_unofficial() -> Nomor {
    create!(Nomor {
        nomor: NOMOR_UJI,
        jalur: "unofficial",
        status: "belum-terhubung",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap()
}

fn payload_pesan() -> serde_json::Value {
    serde_json::json!({
        "nomor": NOMOR_UJI,
        "pengirim": "628111222333",
        "grup": false,
        "teks": "Halo dari gateway",
        "waktu": 1_700_000_000_i64,
        "id_eksternal": "wa-m1",
        "nama_kontak": "Budi",
    })
}

// ---------- Endpoint internal: pesan masuk ----------

#[laravel::test]
async fn internal_pesan_token_salah_401(app: Application) {
    let _ = nomor_unofficial().await;
    app.post("/internal/gateway/pesan")
        .header("x-gateway-token", "salah")
        .json(payload_pesan())
        .await
        .assert_status(401);
    app.post("/internal/gateway/pesan")
        .json(payload_pesan())
        .await
        .assert_status(401);
    assert_eq!(Pesan::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn internal_pesan_tersimpan_ke_percakapan(app: Application) {
    let _ = &app;
    let _ = nomor_unofficial().await;
    app.post("/internal/gateway/pesan")
        .header("x-gateway-token", TOKEN)
        .json(payload_pesan())
        .await
        .assert_ok()
        .assert_json_path("data.diterima", true)
        .assert_json_path("data.disimpan", true);
    let percakapan = Percakapan::query().get().await.unwrap();
    assert_eq!(percakapan.len(), 1);
    assert_eq!(percakapan[0].kontak, "628111222333");
    let pesan = Pesan::query().get().await.unwrap();
    assert_eq!(pesan.len(), 1);
    assert_eq!(pesan[0].isi.as_deref(), Some("Halo dari gateway"));

    // Duplikat id eksternal yang sama tidak membuat pesan kedua.
    app.post("/internal/gateway/pesan")
        .header("x-gateway-token", TOKEN)
        .json(payload_pesan())
        .await
        .assert_ok()
        .assert_json_path("data.disimpan", false);
    assert_eq!(Pesan::query().count().await.unwrap(), 1);
}

#[laravel::test]
async fn internal_pesan_grup_diakui_tapi_dibuang(app: Application) {
    let _ = &app;
    let _ = nomor_unofficial().await;
    let mut p = payload_pesan();
    p["grup"] = serde_json::json!(true);
    p["grup_id"] = serde_json::json!("120363000@g.us");
    p["nama_grup"] = serde_json::json!("Grup Uji");
    app.post("/internal/gateway/pesan")
        .header("x-gateway-token", TOKEN)
        .json(p)
        .await
        .assert_ok()
        .assert_json_path("data.diterima", true)
        .assert_json_path("data.disimpan", false);
    // Seam Rencana 6: belum ada tabel grup, jadi tidak ada baris pesan.
    assert_eq!(Pesan::query().count().await.unwrap(), 0);
    assert_eq!(Percakapan::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn internal_pesan_nomor_tak_dikenal_404(app: Application) {
    let _ = &app;
    let mut p = payload_pesan();
    p["nomor"] = serde_json::json!("628000111222");
    app.post("/internal/gateway/pesan")
        .header("x-gateway-token", TOKEN)
        .json(p)
        .await
        .assert_status(404);
}

// ---------- Endpoint internal: laporan status ----------

#[laravel::test]
async fn internal_status_memperbarui_nomor(app: Application) {
    let _ = &app;
    let n = nomor_unofficial().await;
    app.post("/internal/gateway/status")
        .header("x-gateway-token", TOKEN)
        .json(serde_json::json!({ "nomor": NOMOR_UJI, "status": "connected" }))
        .await
        .assert_ok();
    let segar = Nomor::find(n.id).await.unwrap().unwrap();
    assert_eq!(segar.status, "connected");
    assert!(segar.status_pada.is_some());
    app.post("/internal/gateway/status")
        .header("x-gateway-token", "salah")
        .json(serde_json::json!({ "nomor": NOMOR_UJI, "status": "qr" }))
        .await
        .assert_status(401);
}

// ---------- API panel unofficial ----------

#[laravel::test]
async fn nomor_bekas_danwa_boleh_ditautkan(app: Application) {
    // Keputusan pemilik 2026-12-05: nomor yang juga dipakai DANWA boleh
    // ditautkan ke ULTIWA sebagai linked device terpisah — tidak ada
    // blokir nomor tertentu lagi. Alur harus sampai ke gateway (QR).
    let user = User::factory().superadmin().create().await.unwrap();
    let _http = client::fake().with(
        "127.0.0.1:13716/nomor",
        client::response().json(
            serde_json::json!({"success":true,"data":{"status":"qr","qr":"QR-DANWA","pairing_code":null},"message":null}),
        ),
    );
    app.post("/api/nomor/unofficial")
        .acting_as(&user)
        .json(serde_json::json!({ "nomor": "6285110504778" }))
        .await
        .assert_ok()
        .assert_json_path("data.nomor", "6285110504778")
        .assert_json_path("data.status", "qr")
        .assert_json_path("data.qr", "QR-DANWA");
    let n = Nomor::first_where(Nomor::nomor.eq("6285110504778"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(n.jalur, "unofficial");
    assert_eq!(n.status, "qr");
}

#[laravel::test]
async fn mulai_tautan_meneruskan_qr_gateway(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let _http = client::fake().with(
        "127.0.0.1:13716/nomor",
        client::response().json(
            serde_json::json!({"success":true,"data":{"status":"qr","qr":"QR-UJI","pairing_code":null},"message":null}),
        ),
    );
    app.post("/api/nomor/unofficial")
        .acting_as(&user)
        .json(serde_json::json!({ "nomor": NOMOR_UJI }))
        .await
        .assert_ok()
        .assert_json_path("data.nomor", NOMOR_UJI)
        .assert_json_path("data.status", "qr")
        .assert_json_path("data.qr", "QR-UJI");
    let n = Nomor::first_where(Nomor::nomor.eq(NOMOR_UJI)).await.unwrap().unwrap();
    assert_eq!(n.jalur, "unofficial");
    assert_eq!(n.status, "qr");
}

#[laravel::test]
async fn mulai_saat_connected_422(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    create!(Nomor {
        nomor: NOMOR_UJI,
        jalur: "unofficial",
        status: "connected",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let http = client::fake().with(
        "127.0.0.1:13716/nomor",
        client::response().json(serde_json::json!({"success":true,"data":{"status":"qr"},"message":null})),
    );
    app.post("/api/nomor/unofficial")
        .acting_as(&user)
        .json(serde_json::json!({ "nomor": NOMOR_UJI }))
        .await
        .assert_status(422);
    http.assert_nothing_sent();
}

#[laravel::test]
async fn status_api_memproxy_dan_menyimpan(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let n = nomor_unofficial().await;
    let _ = n;
    let _http = client::fake().with(
        &format!("127.0.0.1:13716/nomor/{NOMOR_UJI}/status"),
        client::response().json(serde_json::json!({"success":true,"data":{"status":"connected","qr":null,"pairing_code":null},"message":null})),
    );
    app.get(&format!("/api/nomor/unofficial/{NOMOR_UJI}/status"))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.status", "connected");
    let segar = Nomor::first_where(Nomor::nomor.eq(NOMOR_UJI)).await.unwrap().unwrap();
    assert_eq!(segar.status, "connected");
}

#[laravel::test]
async fn hapus_unofficial_memanggil_gateway_dan_menghapus_baris(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let _ = nomor_unofficial().await;
    let http = client::fake().with(
        &format!("127.0.0.1:13716/nomor/{NOMOR_UJI}"),
        client::response().json(serde_json::json!({"success":true,"data":{"terhapus":true},"message":null})),
    );
    app.delete(&format!("/api/nomor/unofficial/{NOMOR_UJI}"))
        .acting_as(&user)
        .await
        .assert_status(204);
    http.assert_sent_count(1);
    assert_eq!(Nomor::query().count().await.unwrap(), 0);
    assert_eq!(LogError::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn hapus_unofficial_gateway_rusak_baris_tanpa_percakapan_tetap_terhapus(app: Application) {
    // Sesi mati di gateway (diwakili balasan 500) tidak boleh memveto
    // penghapusan lokal — dulu panggilan gateway yang gagal membatalkan
    // seluruh DELETE (kasus needs-manual pemilik 2026-12-05).
    let user = User::factory().superadmin().create().await.unwrap();
    let _ = nomor_unofficial().await;
    let _http = client::fake().with(
        &format!("127.0.0.1:13716/nomor/{NOMOR_UJI}"),
        client::response()
            .status(500)
            .json(serde_json::json!({"success":false,"data":null,"message":"gateway meledak"})),
    );
    app.delete(&format!("/api/nomor/unofficial/{NOMOR_UJI}"))
        .acting_as(&user)
        .await
        .assert_status(204);
    assert_eq!(Nomor::query().count().await.unwrap(), 0);
    let log = LogError::query().get().await.unwrap();
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].level, "peringatan");
    assert_eq!(log[0].sumber, "gateway");
}

#[laravel::test]
async fn hapus_unofficial_gateway_rusak_baris_dengan_percakapan_jadi_terputus(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let n = nomor_unofficial().await;
    create!(Percakapan {
        nomor_id: n.id,
        kontak: "628111222333",
        nama_kontak: Some("Budi"),
        status_bot: "aktif",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let _http = client::fake().with(
        &format!("127.0.0.1:13716/nomor/{NOMOR_UJI}"),
        client::response()
            .status(500)
            .json(serde_json::json!({"success":false,"data":null,"message":"gateway meledak"})),
    );
    app.delete(&format!("/api/nomor/unofficial/{NOMOR_UJI}"))
        .acting_as(&user)
        .await
        .assert_status(204);
    // Anti-yatim tetap berlaku: baris dipertahankan sebagai terputus.
    let segar = Nomor::find(n.id).await.unwrap().unwrap();
    assert_eq!(segar.status, "terputus");
    let log = LogError::query().get().await.unwrap();
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].level, "peringatan");
    assert_eq!(log[0].sumber, "gateway");
    assert_eq!(log[0].nomor_id, Some(n.id));
}

// ---------- Putuskan (sesi berhenti, kredensial + baris dipertahankan) ----------

#[laravel::test]
async fn putus_unofficial_menandai_terputus_dan_memanggil_gateway(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    create!(Nomor {
        nomor: NOMOR_UJI,
        jalur: "unofficial",
        status: "connected",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    // Rute /putus di gateway = berhenti(hapusSesi:false): kredensial
    // dipertahankan di sisi gateway; di sini cukup buktikan rute itu
    // yang dipanggil dan baris beralih ke terputus TANPA terhapus.
    let http = client::fake().with(
        &format!("127.0.0.1:13716/nomor/{NOMOR_UJI}/putus"),
        client::response().json(serde_json::json!({"success":true,"data":{"terputus":true},"message":null})),
    );
    app.post(&format!("/api/nomor/unofficial/{NOMOR_UJI}/putus"))
        .acting_as(&user)
        .await
        .assert_status(204);
    http.assert_sent_count(1);
    assert_eq!(Nomor::query().count().await.unwrap(), 1);
    let segar = Nomor::first_where(Nomor::nomor.eq(NOMOR_UJI)).await.unwrap().unwrap();
    assert_eq!(segar.status, "terputus");
    assert!(segar.status_pada.is_some());
    assert_eq!(LogError::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn putus_unofficial_gateway_rusak_tetap_terputus(app: Application) {
    // Prinsip yang sama dengan hapus (commit 01008f9): gateway yang
    // gagal tidak memveto hasil lokal; kegagalan tercatat di Log Error.
    let user = User::factory().superadmin().create().await.unwrap();
    let n = create!(Nomor {
        nomor: NOMOR_UJI,
        jalur: "unofficial",
        status: "connected",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let _http = client::fake().with(
        &format!("127.0.0.1:13716/nomor/{NOMOR_UJI}/putus"),
        client::response()
            .status(500)
            .json(serde_json::json!({"success":false,"data":null,"message":"gateway meledak"})),
    );
    app.post(&format!("/api/nomor/unofficial/{NOMOR_UJI}/putus"))
        .acting_as(&user)
        .await
        .assert_status(204);
    let segar = Nomor::find(n.id).await.unwrap().unwrap();
    assert_eq!(segar.status, "terputus");
    let log = LogError::query().get().await.unwrap();
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].level, "peringatan");
    assert_eq!(log[0].sumber, "gateway");
    assert_eq!(log[0].nomor_id, Some(n.id));
}

#[laravel::test]
async fn sambung_ulang_dari_terputus_masuk_alur_mulai(app: Application) {
    // Sambungkan ulang memakai alur mulai yang sama: baris terputus
    // harus tembus ke gateway (QR tampil bila kredensial tak berlaku).
    let user = User::factory().superadmin().create().await.unwrap();
    create!(Nomor {
        nomor: NOMOR_UJI,
        jalur: "unofficial",
        status: "terputus",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let _http = client::fake().with(
        "127.0.0.1:13716/nomor",
        client::response().json(
            serde_json::json!({"success":true,"data":{"status":"qr","qr":"QR-SAMBUNG","pairing_code":null},"message":null}),
        ),
    );
    app.post("/api/nomor/unofficial")
        .acting_as(&user)
        .json(serde_json::json!({ "nomor": NOMOR_UJI }))
        .await
        .assert_ok()
        .assert_json_path("data.status", "qr")
        .assert_json_path("data.qr", "QR-SAMBUNG");
    let segar = Nomor::first_where(Nomor::nomor.eq(NOMOR_UJI)).await.unwrap().unwrap();
    assert_eq!(segar.status, "qr");
}

#[laravel::test]
async fn hapus_setelah_putus_tetap_bisa_dihapus(app: Application) {
    // Setelah Putuskan (tak ada sesi hidup di gateway), Hapus tetap
    // harus tuntas: panggilan DELETE ke gateway + baris hilang.
    let user = User::factory().superadmin().create().await.unwrap();
    create!(Nomor {
        nomor: NOMOR_UJI,
        jalur: "unofficial",
        status: "connected",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    {
        let _http = client::fake().with(
            &format!("127.0.0.1:13716/nomor/{NOMOR_UJI}/putus"),
            client::response().json(serde_json::json!({"success":true,"data":{"terputus":true},"message":null})),
        );
        app.post(&format!("/api/nomor/unofficial/{NOMOR_UJI}/putus"))
            .acting_as(&user)
            .await
            .assert_status(204);
    }
    assert_eq!(
        Nomor::first_where(Nomor::nomor.eq(NOMOR_UJI))
            .await
            .unwrap()
            .unwrap()
            .status,
        "terputus"
    );
    {
        let _http = client::fake().with(
            &format!("127.0.0.1:13716/nomor/{NOMOR_UJI}"),
            client::response().json(serde_json::json!({"success":true,"data":{"terhapus":true},"message":null})),
        );
        app.delete(&format!("/api/nomor/unofficial/{NOMOR_UJI}"))
            .acting_as(&user)
            .await
            .assert_status(204);
    }
    assert_eq!(Nomor::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn daftar_nomor_mengekspos_punya_percakapan(app: Application) {
    // Panel memakai field ini untuk dialog Hapus: berriwayat -> ditandai
    // terputus & riwayat dipertahankan; tanpa riwayat -> hilang permanen.
    let user = User::factory().superadmin().create().await.unwrap();
    let n = nomor_unofficial().await;
    app.get("/api/nomor")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.items.0.punya_percakapan", false);
    create!(Percakapan {
        nomor_id: n.id,
        kontak: "628111222333",
        nama_kontak: Some("Budi"),
        status_bot: "aktif",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    app.get("/api/nomor")
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.items.0.punya_percakapan", true);
}

async fn nomor_official(nomor: &str) -> Nomor {
    create!(Nomor {
        nomor: nomor,
        jalur: "official",
        status: "terhubung",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap()
}

// ---------- Registrasi ganda: satu nomor, dua jalur ----------

#[laravel::test]
async fn official_ada_unofficial_tetap_bisa_ditautkan(app: Application) {
    // Keputusan pemilik 2026-12-05: baris official untuk nomor yang sama
    // TIDAK menghalangi penautan unofficial — dua baris hidup berdampingan.
    let user = User::factory().superadmin().create().await.unwrap();
    let off = nomor_official(NOMOR_UJI).await;
    let _http = client::fake().with(
        "127.0.0.1:13716/nomor",
        client::response().json(
            serde_json::json!({"success":true,"data":{"status":"qr","qr":"QR-GANDA","pairing_code":null},"message":null}),
        ),
    );
    app.post("/api/nomor/unofficial")
        .acting_as(&user)
        .json(serde_json::json!({ "nomor": NOMOR_UJI }))
        .await
        .assert_ok()
        .assert_json_path("data.status", "qr")
        .assert_json_path("data.qr", "QR-GANDA");
    assert_eq!(Nomor::query().count().await.unwrap(), 2);
    let un = Nomor::cari(NOMOR_UJI, "unofficial").await.unwrap().unwrap();
    assert_eq!(un.status, "qr");
    assert!(!un.aktif, "baris unofficial baru mulai nonaktif");
    // Baris official tidak berubah sama sekali.
    let segar = Nomor::find(off.id).await.unwrap().unwrap();
    assert_eq!(segar.jalur, "official");
    assert_eq!(segar.status, "terhubung");
}

#[laravel::test]
async fn internal_status_dua_jalur_hanya_unofficial(app: Application) {
    let _ = &app;
    let off = nomor_official(NOMOR_UJI).await;
    let un = nomor_unofficial().await;
    app.post("/internal/gateway/status")
        .header("x-gateway-token", TOKEN)
        .json(serde_json::json!({ "nomor": NOMOR_UJI, "status": "connected" }))
        .await
        .assert_ok();
    assert_eq!(Nomor::find(un.id).await.unwrap().unwrap().status, "connected");
    assert_eq!(Nomor::find(off.id).await.unwrap().unwrap().status, "terhubung");
}

#[laravel::test]
async fn internal_pesan_dua_jalur_mendarat_di_unofficial(app: Application) {
    let _ = &app;
    let _off = nomor_official(NOMOR_UJI).await;
    let un = nomor_unofficial().await;
    app.post("/internal/gateway/pesan")
        .header("x-gateway-token", TOKEN)
        .json(payload_pesan())
        .await
        .assert_ok()
        .assert_json_path("data.disimpan", true);
    let percakapan = Percakapan::query().get().await.unwrap();
    assert_eq!(percakapan.len(), 1);
    assert_eq!(percakapan[0].nomor_id, un.id);
}

#[laravel::test]
async fn api_unofficial_butuh_login(app: Application) {
    let _ = &app;
    app.post("/api/nomor/unofficial")
        .json(serde_json::json!({ "nomor": NOMOR_UJI }))
        .await
        .assert_status(401);
    app.get(&format!("/api/nomor/unofficial/{NOMOR_UJI}/status"))
        .await
        .assert_status(401);
    app.delete(&format!("/api/nomor/unofficial/{NOMOR_UJI}"))
        .await
        .assert_status(401);
    app.post(&format!("/api/nomor/unofficial/{NOMOR_UJI}/putus"))
        .await
        .assert_status(401);
}
