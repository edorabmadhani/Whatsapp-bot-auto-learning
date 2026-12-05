use laravel::testing::prelude::*;
use serde_json::{Value, json};

use app::models::User;

async fn buat_token(app: &Application, user: &User, cakupan: &str) -> (u64, String) {
    let response = app
        .post("/api/mcp/token")
        .acting_as(user)
        .json(json!({ "nama": "uji", "cakupan": cakupan }))
        .await;
    response.assert_created();
    let body = response.json();
    (
        body["data"]["id"].as_u64().unwrap(),
        body["data"]["token"].as_str().unwrap().to_owned(),
    )
}

async fn rpc(app: &Application, token: Option<&str>, body: Value) -> laravel::testing::TestResponse {
    let req = app.post("/mcp");
    let req = match token {
        Some(t) => req.header("authorization", &format!("Bearer {t}")),
        None => req,
    };
    req.json(body).await
}

#[laravel::test]
async fn tanpa_token_401(app: Application) {
    rpc(
        &app,
        None,
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }),
    )
    .await
    .assert_status(401);
}

#[laravel::test]
async fn initialize_dan_daftar_alat(app: Application) {
    let user = User::factory().create().await.unwrap();
    let (_, token) = buat_token(&app, &user, "baca").await;

    rpc(
        &app,
        Some(&token),
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }),
    )
    .await
    .assert_ok()
    .assert_json_path("result.serverInfo.name", "ultiwa");

    let response = rpc(
        &app,
        Some(&token),
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {} }),
    )
    .await;
    response.assert_ok();
    let body = response.json();
    let nama: Vec<&str> = body["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    assert!(
        nama.contains(&"ringkasan"),
        "tools/list harus memuat ringkasan: {nama:?}"
    );
}

#[laravel::test]
async fn panggil_ringkasan(app: Application) {
    let user = User::factory().create().await.unwrap();
    let (_, token) = buat_token(&app, &user, "baca").await;

    let response = rpc(
        &app,
        Some(&token),
        json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "name": "ringkasan", "arguments": {} } }),
    )
    .await;
    response.assert_ok();
    let teks = response.json()["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(
        teks.contains("\"mode_jalur\""),
        "ringkasan harus memuat mode_jalur: {teks}"
    );
    assert!(!teks.contains("kir_"), "ringkasan tidak boleh memuat API key: {teks}");
}

#[laravel::test]
async fn token_dicabut_401(app: Application) {
    let user = User::factory().create().await.unwrap();
    let (id, token) = buat_token(&app, &user, "baca").await;

    app.delete(&format!("/api/mcp/token/{id}"))
        .acting_as(&user)
        .await
        .assert_no_content();

    rpc(
        &app,
        Some(&token),
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }),
    )
    .await
    .assert_status(401);
}

#[laravel::test]
async fn cakupan_baca_tidak_boleh_ubah(app: Application) {
    app::mcp::daftar_alat_uji(app::mcp::AlatDef {
        nama: "uji_ubah",
        deskripsi: "tool ubah khusus test",
        tingkat: app::mcp::Tingkat::Tulis,
        panggil: |_arg| Box::pin(async { Ok(json!({ "ok": true })) }),
    });

    let user = User::factory().create().await.unwrap();
    let (_, token) = buat_token(&app, &user, "baca").await;

    let response = rpc(
        &app,
        Some(&token),
        json!({ "jsonrpc": "2.0", "id": 9, "method": "tools/call", "params": { "name": "uji_ubah", "arguments": {} } }),
    )
    .await;
    response.assert_ok();
    let body = response.json();
    assert_eq!(body["error"]["code"], json!(-32001));
    assert_eq!(body["error"]["message"], json!("Token ini hanya boleh membaca"));
}

#[laravel::test]
async fn token_hanya_tampil_sekali(app: Application) {
    let user = User::factory().create().await.unwrap();
    let (_, token) = buat_token(&app, &user, "baca").await;

    let response = app.get("/api/mcp/token").acting_as(&user).await;
    response.assert_ok();
    assert!(
        !response.text().contains(&token),
        "daftar token tidak boleh memuat token utuh"
    );
}
