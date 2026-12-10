use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

use app::models::{BankJawaban, SumberData, Usaha, User};

async fn usaha() -> Usaha {
    Usaha::utama().await.unwrap()
}

#[laravel::test]
async fn crud_bank_dan_sumber(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let u = usaha().await;
    app.post("/api/bank")
        .acting_as(&user)
        .json(serde_json::json!({
            "usaha_id": u.id, "pemicu": "harga cuci mobil berapa",
            "jawaban": "Harga cuci mulai {{harga_cuci}}", "kata_unit": "mobil"
        }))
        .await
        .assert_created()
        .assert_json_path("data.kata_unit", "mobil");
    app.get(&format!("/api/bank?usaha_id={}", u.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.total", 1);
    app.post("/api/sumber-data")
        .acting_as(&user)
        .json(serde_json::json!({
            "usaha_id": u.id, "nama": "Mawis HTTP", "jenis": "http",
            "url": "https://data.contoh.id/harga", "token": "token-sumber-rahasia-9876"
        }))
        .await
        .assert_created()
        .assert_json_path("data.token", "****9876");
    app.get("/api/bank").await.assert_status(401);
    app.get("/api/sumber-data").await.assert_status(401);
}

#[laravel::test]
async fn render_http_dan_mcp(app: Application) {
    let _ = &app;
    let u = usaha().await;
    create!(SumberData {
        usaha_id: u.id, nama: "HTTP", jenis: "http",
        url: "https://data.contoh.id/harga", dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let _http = client::fake().with(
        "data.contoh.id/harga*",
        client::response().json(serde_json::json!({ "nilai": "Rp50.000" })),
    );
    let hasil = app::bank::render("Harga cuci {{harga_cuci}} ya", u.id).await.unwrap();
    assert_eq!(hasil, "Harga cuci Rp50.000 ya");
}

#[laravel::test]
async fn render_mcp_tools_call(app: Application) {
    let _ = &app;
    let u = usaha().await;
    create!(SumberData {
        usaha_id: u.id, nama: "MCP Mawis", jenis: "mcp",
        url: "https://data.contoh.id/mcp", token: Some("token-mcp-1"),
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let http = client::fake().with(
        "data.contoh.id/mcp",
        client::response().json(serde_json::json!({
            "jsonrpc": "2.0", "id": 1,
            "result": { "content": [{ "type": "text", "text": "Oli Shell Rp85.000" }] }
        })),
    );
    let hasil = app::bank::render("Harga {{produk:oli}}", u.id).await.unwrap();
    assert_eq!(hasil, "Harga Oli Shell Rp85.000");
    http.assert_sent(|req| {
        let body: serde_json::Value = req.json().unwrap();
        body["method"] == "tools/call"
            && body["params"]["name"] == "produk:oli"
            && body["params"]["arguments"]["kunci"] == "oli"
    });
}

#[laravel::test]
async fn render_tidak_teratasi_err(app: Application) {
    let _ = &app;
    let u = usaha().await;
    let gagal = app::bank::render("Harga {{tidak_ada}}", u.id).await.unwrap_err();
    assert_eq!(gagal, vec!["tidak_ada".to_string()]);
}

#[laravel::test]
async fn cocok_ambang_dan_unit(app: Application) {
    let _ = &app;
    let u = usaha().await;
    let b = create!(BankJawaban {
        usaha_id: u.id, pemicu: "harga cuci mobil berapa", jawaban: "Mulai 50rb",
        kata_unit: Some("mobil"), dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let entri = vec![b];
    // Skor 1.0 + unit disebut → cocok.
    assert!(app::bank::cari_cocok(&entri, "Harga cuci mobil berapa?").is_some());
    // Unit tidak disebut → tidak cocok walau mirip.
    assert!(app::bank::cari_cocok(&entri, "harga cuci berapa").is_none());
    // Jauh di bawah ambang → tidak cocok.
    assert!(app::bank::cari_cocok(&entri, "apakah besok buka").is_none());
}
