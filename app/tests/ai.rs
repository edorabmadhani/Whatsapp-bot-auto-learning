use laravel::http::client;
use laravel::model::{create, update};
use laravel::testing::prelude::*;

use app::models::ProviderAi;
use app::models::percakapan::dari_epoch;

async fn provider_api_key() -> ProviderAi {
    create!(ProviderAi {
        nama: "Uji API",
        metode_auth: "api_key",
        base_url: Some("https://ai.contoh.id/v1"),
        api_key: Some("kunci-rahasia-1234"),
        status_koneksi: "belum",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap()
}

async fn provider_oauth(kedaluwarsa_detik: i64, refresh: &str) -> ProviderAi {
    create!(ProviderAi {
        nama: "Uji Claude",
        metode_auth: "oauth",
        jenis_preset: Some("claude"),
        oauth_access: Some("akses-lama-9999"),
        oauth_refresh: Some(refresh),
        oauth_kedaluwarsa_pada: Some(dari_epoch(laravel::now().timestamp().as_second() + kedaluwarsa_detik)),
        status_koneksi: "terhubung",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap()
}

fn balasan_chat(teks: &str) -> serde_json::Value {
    serde_json::json!({ "choices": [{ "message": { "role": "assistant", "content": teks } }] })
}

#[laravel::test]
async fn panggil_api_key(app: Application) {
    let _ = &app;
    let p = provider_api_key().await;
    let http = client::fake().with(
        "ai.contoh.id/v1/chat/completions",
        client::response().json(balasan_chat("Siap membantu")),
    );
    let hasil = app::ai::pemanggil::panggil(&p, "model-x", "sistem", "halo")
        .await
        .unwrap();
    assert_eq!(hasil, "Siap membantu");
    http.assert_sent(|req| req.header("authorization") == Some("Bearer kunci-rahasia-1234"));
}

#[laravel::test]
async fn deteksi_model_api_key(app: Application) {
    let _ = &app;
    let p = provider_api_key().await;
    let _http = client::fake().with(
        "ai.contoh.id/v1/models",
        client::response().json(serde_json::json!({ "data": [{ "id": "m1" }, { "id": "m2" }] })),
    );
    let model = app::ai::pemanggil::deteksi_model_api_key(&p).await.unwrap();
    assert_eq!(model, vec!["m1".to_string(), "m2".to_string()]);
}

#[laravel::test]
async fn oauth_token_segresh_tidak_refresh(app: Application) {
    let _ = &app;
    let p = provider_oauth(3600, "refresh-abc-7777").await;
    let http = client::fake().with(
        "oauth.contoh.id/claude/chat/completions",
        client::response().json(balasan_chat("Halo dari claude")),
    );
    let hasil = app::ai::pemanggil::panggil(&p, "claude-x", "sistem", "halo")
        .await
        .unwrap();
    assert_eq!(hasil, "Halo dari claude");
    http.assert_sent(|req| req.header("authorization") == Some("Bearer akses-lama-9999"));
    http.assert_sent_count(1);
}

#[laravel::test]
async fn oauth_kedaluwarsa_refresh_lalu_panggil(app: Application) {
    let _ = &app;
    let p = provider_oauth(-10, "refresh-abc-7777").await;
    let http = client::fake()
        .with(
            "oauth.contoh.id/claude/token",
            client::response().json(serde_json::json!({
                "access_token": "akses-baru-5555", "refresh_token": "refresh-baru-6666", "expires_in": 3600
            })),
        )
        .with(
            "oauth.contoh.id/claude/chat/completions",
            client::response().json(balasan_chat("Segar")),
        );
    let hasil = app::ai::pemanggil::panggil(&p, "claude-x", "sistem", "halo")
        .await
        .unwrap();
    assert_eq!(hasil, "Segar");
    http.assert_sent(|req| req.header("authorization") == Some("Bearer akses-baru-5555"));
    let segar = ProviderAi::find(p.id).await.unwrap().unwrap();
    assert_eq!(segar.status_koneksi, "terhubung");
    assert_eq!(segar.oauth_access.as_ref().map(|v| v.as_str()), Some("akses-baru-5555"));
}

#[laravel::test]
async fn oauth_refresh_gagal_status_gagal(app: Application) {
    let _ = &app;
    let p = provider_oauth(-10, "refresh-abc-7777").await;
    let _http = client::fake().with("oauth.contoh.id/claude/token", 401);
    let hasil = app::ai::pemanggil::panggil(&p, "claude-x", "sistem", "halo").await;
    assert!(hasil.is_err());
    let segar = ProviderAi::find(p.id).await.unwrap().unwrap();
    assert_eq!(segar.status_koneksi, "gagal");
}

#[laravel::test]
async fn preset_belum_dikonfigurasi(app: Application) {
    let _ = &app;
    // Antigravity: client_id bawaan ada, tetapi client_secret wajib hanya
    // dari env deploy (kosong di testing) → belum terkonfigurasi.
    assert!(!app::ai::preset("antigravity").terkonfigurasi());
    assert!(
        app::ai::preset("antigravity")
            .alasan_belum()
            .unwrap()
            .contains("kredensial client dari pemilik")
    );
    // Preset lain kini punya bawaan publik terverifikasi.
    assert!(app::ai::preset("claude").terkonfigurasi());
    assert!(app::ai::preset("codex").terkonfigurasi());
    assert!(app::ai::preset("grok").terkonfigurasi());
    let mut p = provider_oauth(3600, "refresh-abc-7777").await;
    update!(p {
        jenis_preset: Some("antigravity")
    })
    .await
    .unwrap();
    let mulai = app::ai::oauth::url_mulai(&mut p).await;
    assert!(mulai.unwrap_err().pesan.contains("kredensial client dari pemilik"));
}
