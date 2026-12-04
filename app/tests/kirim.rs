use laravel::http::client;
use laravel::testing::prelude::*;

use app::models::{KoneksiKirim, User};

fn profil() -> serde_json::Value {
    serde_json::json!({"success":true,"data":{"phone":{"display_phone_number":"+62 812-3456-7890"},"scopes":["messages:send"]}})
}

#[laravel::test]
async fn key_benar_disimpan(app: Application) {
    let user = User::factory().create().await.unwrap();
    let http = client::fake().with("api.kirim.ozolab.id/v1/me", client::response().json(profil()));

    let response = app
        .post("/api/kirim")
        .acting_as(&user)
        .json(serde_json::json!({ "api_key": "kir_test_a1b2" }))
        .await;
    response
        .assert_created()
        .assert_json_path("data.nomor", "6281234567890")
        .assert_json_path("data.api_key", "****a1b2");

    http.assert_sent(|req| req.header("authorization") == Some("Bearer kir_test_a1b2"));

    let mentah: Option<String> = laravel::db::table("koneksi_kirim")
        .value("api_key")
        .await
        .unwrap();
    assert_ne!(mentah.as_deref(), Some("kir_test_a1b2"));
}

#[laravel::test]
async fn key_ditolak_tidak_disimpan(app: Application) {
    let user = User::factory().create().await.unwrap();
    let _http = client::fake().with("api.kirim.ozolab.id/v1/me", 401);

    app.post("/api/kirim")
        .acting_as(&user)
        .json(serde_json::json!({ "api_key": "kir_salah" }))
        .await
        .assert_status(422)
        .assert_json_path("message", "API key Kirim ditolak");

    assert_eq!(KoneksiKirim::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn kirim_mati(app: Application) {
    let user = User::factory().create().await.unwrap();
    let _http = client::fake().with("api.kirim.ozolab.id/v1/me", client::failed_connection());

    app.post("/api/kirim")
        .acting_as(&user)
        .json(serde_json::json!({ "api_key": "kir_test_a1b2" }))
        .await
        .assert_status(502)
        .assert_json_path("message", "Kirim tidak bisa dihubungi");

    assert_eq!(KoneksiKirim::query().count().await.unwrap(), 0);
}

#[laravel::test]
async fn nomor_sama_diperbarui(app: Application) {
    let user = User::factory().create().await.unwrap();
    let _http = client::fake().with("api.kirim.ozolab.id/v1/me", client::response().json(profil()));

    app.post("/api/kirim")
        .acting_as(&user)
        .json(serde_json::json!({ "api_key": "kir_test_a1b2" }))
        .await
        .assert_created();
    app.post("/api/kirim")
        .acting_as(&user)
        .json(serde_json::json!({ "api_key": "kir_test_c3d4" }))
        .await
        .assert_created()
        .assert_json_path("data.api_key", "****c3d4");

    assert_eq!(KoneksiKirim::query().count().await.unwrap(), 1);
}

#[laravel::test]
async fn json_tidak_pernah_bocor(app: Application) {
    let user = User::factory().create().await.unwrap();
    let _http = client::fake().with("api.kirim.ozolab.id/v1/me", client::response().json(profil()));

    app.post("/api/kirim")
        .acting_as(&user)
        .json(serde_json::json!({ "api_key": "kir_test_a1b2" }))
        .await
        .assert_created();

    let response = app.get("/api/kirim").acting_as(&user).await;
    response.assert_ok();
    let body = format!("{:?}", response);
    assert!(!body.contains("kir_test_a1b2"), "key mentah bocor di GET /api/kirim");
}
