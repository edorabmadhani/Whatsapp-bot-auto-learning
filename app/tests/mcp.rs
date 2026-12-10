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
    let user = User::factory().superadmin().create().await.unwrap();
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
    let user = User::factory().superadmin().create().await.unwrap();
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
    let user = User::factory().superadmin().create().await.unwrap();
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

    let user = User::factory().superadmin().create().await.unwrap();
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
async fn token_statis_punya_kedaluwarsa_bawaan_90_hari(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let response = app
        .post("/api/mcp/token")
        .acting_as(&user)
        .json(json!({ "nama": "uji-kedaluwarsa", "cakupan": "baca" }))
        .await;
    response.assert_created();
    let kedaluwarsa = response.json()["data"]["kedaluwarsa_pada"].as_i64().unwrap();
    let sekarang = laravel::now().timestamp().as_second();
    let hari = (kedaluwarsa - sekarang) / 86400;
    assert!(
        (89..=90).contains(&hari),
        "kedaluwarsa bawaan harus ±90 hari, dapat {hari}"
    );

    // Di atas 90 hari ditolak.
    let response = app
        .post("/api/mcp/token")
        .acting_as(&user)
        .json(json!({ "nama": "uji-120", "cakupan": "baca", "masa_berlaku_hari": 120 }))
        .await;
    response.assert_status(422);

    // Masa berlaku khusus yang sah diterima.
    let response = app
        .post("/api/mcp/token")
        .acting_as(&user)
        .json(json!({ "nama": "uji-30", "cakupan": "baca", "masa_berlaku_hari": 30 }))
        .await;
    response.assert_created();
    let kedaluwarsa = response.json()["data"]["kedaluwarsa_pada"].as_i64().unwrap();
    let hari = (kedaluwarsa - laravel::now().timestamp().as_second()) / 86400;
    assert!(
        (29..=30).contains(&hari),
        "kedaluwarsa khusus harus ±30 hari, dapat {hari}"
    );
}

#[laravel::test]
async fn token_statis_kedaluwarsa_ditolak(app: Application) {
    use laravel::model::update;
    let user = User::factory().superadmin().create().await.unwrap();
    let (id, token) = buat_token(&app, &user, "baca").await;

    // Token segar bekerja.
    rpc(
        &app,
        Some(&token),
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }),
    )
    .await
    .assert_ok();

    // Mundurkan kedaluwarsa ke masa lalu -> 401 dengan pesan jelas.
    let mut baris = app::models::TokenMcp::find(id).await.unwrap().unwrap();
    update!(baris {
        kedaluwarsa_pada: Some(app::models::percakapan::dari_epoch(
            laravel::now().timestamp().as_second() - 60,
        ))
    })
    .await
    .unwrap();
    let response = rpc(
        &app,
        Some(&token),
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }),
    )
    .await;
    response.assert_status(401);
    assert!(
        response.text().contains("kedaluwarsa"),
        "pesan 401 harus menyebut kedaluwarsa: {}",
        response.text()
    );
}

#[laravel::test]
async fn get_mcp_405_dengan_allow_post(app: Application) {
    let response = app.get("/mcp").await;
    response.assert_status(405);
    let allow = response.header("allow").unwrap().to_owned();
    assert!(allow.contains("POST"), "header Allow harus memuat POST: {allow}");
}

#[laravel::test]
async fn jejak_menyamarkan_rahasia_bersarang(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let (_, token) = buat_token(&app, &user, "baca").await;

    let response = rpc(
        &app,
        Some(&token),
        json!({
            "jsonrpc": "2.0", "id": 5, "method": "tools/call",
            "params": { "name": "ringkasan", "arguments": {
                "meta": { "api_key": "rahasia-super-123456" },
                "daftar": [{ "refresh_token": "token-nested-987654" }],
            } },
        }),
    )
    .await;
    response.assert_ok();

    let jejak = app::models::JejakMcp::query().get().await.unwrap();
    let j = jejak.iter().find(|j| j.tool == "ringkasan").expect("jejak ringkasan");
    let argumen = j.argumen.clone().unwrap_or_default();
    assert!(
        !argumen.contains("rahasia-super-123456"),
        "api_key bersarang bocor: {argumen}"
    );
    assert!(
        !argumen.contains("token-nested-987654"),
        "refresh_token di array bocor: {argumen}"
    );
    assert!(
        argumen.contains("****3456"),
        "masking harus **** + 4 terakhir: {argumen}"
    );
    assert!(
        argumen.contains("****7654"),
        "masking harus **** + 4 terakhir: {argumen}"
    );
}

#[laravel::test]
async fn token_hanya_tampil_sekali(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let (_, token) = buat_token(&app, &user, "baca").await;

    let response = app.get("/api/mcp/token").acting_as(&user).await;
    response.assert_ok();
    assert!(
        !response.text().contains(&token),
        "daftar token tidak boleh memuat token utuh"
    );
}
