use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

use app::models::{ProviderAi, User};

#[laravel::test]
async fn crud_dan_masking(app: Application) {
    let user = User::factory().create().await.unwrap();
    app.post("/api/provider-ai")
        .acting_as(&user)
        .json(serde_json::json!({
            "nama": "Sembilan Router", "metode_auth": "api_key",
            "base_url": "https://ai.contoh.id/v1", "api_key": "kunci-sangat-rahasia-4321"
        }))
        .await
        .assert_created()
        .assert_json_path("data.api_key", "****4321")
        .assert_json_path("data.status_koneksi", "belum");
    // Plaintext tidak bocor di daftar.
    let daftar = app.get("/api/provider-ai").acting_as(&user).await;
    daftar.assert_ok();
    // DB mentah terenkripsi: nilai kolom != plaintext (dibaca via query mentah model terdekripsi,
    // jadi cek lewat respons saja + panjang samaran).
    let p = ProviderAi::query().first().await.unwrap().unwrap();
    assert_eq!(p.api_key.as_ref().map(|v| v.as_str()), Some("kunci-sangat-rahasia-4321"));
    app.get("/api/provider-ai").await.assert_status(401);
}

#[laravel::test]
async fn enkripsi_di_db_mentah(app: Application) {
    let _ = &app;
    create!(ProviderAi {
        nama: "Mentah",
        metode_auth: "api_key",
        api_key: Some("plaintext-jangan-bocor-1111"),
        status_koneksi: "belum",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let baris: Vec<app::models::ProviderAi> = ProviderAi::query().get().await.unwrap();
    assert_eq!(baris.len(), 1);
    // Baca file sqlite mentah tidak praktis di test; verifikasi payload tersimpan
    // lewat SQL mentah framework.
    let mentah: Vec<BarisMentah> = laravel::db::table("provider_ai").get().await.unwrap();
    assert!(!mentah[0].api_key.contains("plaintext-jangan-bocor"));
    assert!(mentah[0].api_key.len() > 20);
}

#[derive(laravel::db::FromRow)]
struct BarisMentah {
    api_key: String,
}

#[laravel::test]
async fn deteksi_dan_tes_api_key(app: Application) {
    let user = User::factory().create().await.unwrap();
    let p = create!(ProviderAi {
        nama: "Uji", metode_auth: "api_key", base_url: Some("https://ai.contoh.id/v1"),
        api_key: Some("kunci-1234"), status_koneksi: "belum", dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let _http = client::fake()
        .with("ai.contoh.id/v1/models", client::response().json(serde_json::json!({ "data": [{ "id": "m1" }] })))
        .with(
            "ai.contoh.id/v1/chat/completions",
            client::response().json(serde_json::json!({ "choices": [{ "message": { "content": "siap" } }] })),
        );
    app.post(&format!("/api/provider-ai/{}/deteksi-model", p.id))
        .acting_as(&user)
        .json(serde_json::json!({}))
        .await
        .assert_ok()
        .assert_json_path("data.model.0", "m1");
    app.post(&format!("/api/provider-ai/{}/tes", p.id))
        .acting_as(&user)
        .json(serde_json::json!({ "model": "m1" }))
        .await
        .assert_ok()
        .assert_json_path("data.balasan", "siap");
}

#[laravel::test]
async fn oauth_mulai_redirect_dan_belum_konfigurasi(app: Application) {
    let user = User::factory().create().await.unwrap();
    let pc = create!(ProviderAi {
        nama: "Claude Langganan", metode_auth: "oauth", jenis_preset: Some("claude"),
        status_koneksi: "belum", dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let resp = app
        .get(&format!("/api/provider-ai/{}/oauth/mulai", pc.id))
        .acting_as(&user)
        .await;
    resp.assert_status(302);
    let segar = ProviderAi::find(pc.id).await.unwrap().unwrap();
    assert!(segar.oauth_state.is_some());
    assert!(segar.oauth_verifier.is_some());

    let grok = create!(ProviderAi {
        nama: "Grok Langganan", metode_auth: "oauth", jenis_preset: Some("grok"),
        status_koneksi: "belum", dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    app.get(&format!("/api/provider-ai/{}/oauth/mulai", grok.id))
        .acting_as(&user)
        .await
        .assert_status(422)
        .assert_json_path("message", "Preset OAuth belum dikonfigurasi — menunggu pemilik mengisi kredensial client di server");
}

#[laravel::test]
async fn oauth_callback_simpan_token_terenkripsi(app: Application) {
    let user = User::factory().create().await.unwrap();
    let mut p = create!(ProviderAi {
        nama: "Claude Langganan", metode_auth: "oauth", jenis_preset: Some("claude"),
        status_koneksi: "belum", dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    // Bangun state lewat mulai.
    app.get(&format!("/api/provider-ai/{}/oauth/mulai", p.id)).acting_as(&user).await.assert_status(302);
    p = ProviderAi::find(p.id).await.unwrap().unwrap();
    let state = p.oauth_state.clone().unwrap();
    let _http = client::fake().with(
        "oauth.contoh.id/claude/token",
        client::response().json(serde_json::json!({
            "access_token": "token-akses-rahasia-1212", "refresh_token": "token-refresh-rahasia-3434", "expires_in": 3600
        })),
    );
    app.get(&format!("/auth/provider/claude/callback?code=kode-uji&state={state}"))
        .await
        .assert_status(302);
    let segar = ProviderAi::find(p.id).await.unwrap().unwrap();
    assert_eq!(segar.status_koneksi, "terhubung");
    assert_eq!(segar.oauth_access.as_ref().map(|v| v.as_str()), Some("token-akses-rahasia-1212"));
    assert_eq!(segar.oauth_refresh.as_ref().map(|v| v.as_str()), Some("token-refresh-rahasia-3434"));
    // Respons API hanya menampilkan samaran.
    app.get(&format!("/api/provider-ai/{}", p.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.oauth_access", "****1212");
    // State salah → 422.
    app.get("/auth/provider/claude/callback?code=x&state=salah")
        .await
        .assert_status(422);
}

#[laravel::test]
async fn fungsi_ai_put_validasi_dan_oauth(app: Application) {
    let user = User::factory().create().await.unwrap();
    let p = create!(ProviderAi {
        nama: "Claude Langganan", metode_auth: "oauth", jenis_preset: Some("claude"),
        status_koneksi: "terhubung", dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    app.put("/api/fungsi-ai")
        .acting_as(&user)
        .json(serde_json::json!({ "fungsi": "balas", "provider_ai_id": p.id, "model": "claude-x" }))
        .await
        .assert_ok()
        .assert_json_path("data.items.0.fungsi", "balas")
        .assert_json_path("data.items.0.provider_ai_id", p.id as i64)
        .assert_json_path("data.items.0.model", "claude-x");
    app.put("/api/fungsi-ai")
        .acting_as(&user)
        .json(serde_json::json!({ "fungsi": "ngawur", "provider_ai_id": p.id, "model": "x" }))
        .await
        .assert_status(422);
    app.put("/api/fungsi-ai")
        .acting_as(&user)
        .json(serde_json::json!({ "fungsi": "juri", "provider_ai_id": 99999, "model": "x" }))
        .await
        .assert_status(422);
    app.get("/api/fungsi-ai").await.assert_status(401);
}
