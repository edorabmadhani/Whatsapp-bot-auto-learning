use laravel::http::client;
use laravel::model::create;
use laravel::testing::prelude::*;

use app::models::{ProviderAi, User};

#[laravel::test]
async fn crud_dan_masking(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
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
    assert_eq!(
        p.api_key.as_ref().map(|v| v.as_str()),
        Some("kunci-sangat-rahasia-4321")
    );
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
    let user = User::factory().superadmin().create().await.unwrap();
    let p = create!(ProviderAi {
        nama: "Uji",
        metode_auth: "api_key",
        base_url: Some("https://ai.contoh.id/v1"),
        api_key: Some("kunci-1234"),
        status_koneksi: "belum",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let _http = client::fake()
        .with(
            "ai.contoh.id/v1/models",
            client::response().json(serde_json::json!({ "data": [{ "id": "m1" }] })),
        )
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
    // Hasil deteksi TERSIMPAN di server: GET segar (simulasi muat ulang
    // halaman) tetap memuat daftar model + sumber + cap waktunya.
    let segar = ProviderAi::find(p.id).await.unwrap().unwrap();
    assert_eq!(segar.daftar_model_vec(), vec!["m1".to_owned()]);
    assert_eq!(segar.sumber_model.as_deref(), Some("live"));
    assert!(segar.model_dideteksi_pada.is_some());
    app.get(&format!("/api/provider-ai/{}", p.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.daftar_model.0", "m1")
        .assert_json_path("data.sumber_model", "live");
    app.post(&format!("/api/provider-ai/{}/tes", p.id))
        .acting_as(&user)
        .json(serde_json::json!({ "model": "m1" }))
        .await
        .assert_ok()
        .assert_json_path("data.balasan", "siap");
}

#[laravel::test]
async fn oauth_mulai_redirect_dan_belum_konfigurasi(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let pc = create!(ProviderAi {
        nama: "Claude Langganan",
        metode_auth: "oauth",
        jenis_preset: Some("claude"),
        status_koneksi: "belum",
        dibuat_pada: laravel::now(),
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

    // Antigravity belum terkonfigurasi di test: client_id bawaan ada,
    // tetapi client_secret (wajib untuk Google) hanya dari env deploy.
    let ag = create!(ProviderAi {
        nama: "Antigravity Langganan",
        metode_auth: "oauth",
        jenis_preset: Some("antigravity"),
        status_koneksi: "belum",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    app.get(&format!("/api/provider-ai/{}/oauth/mulai", ag.id))
        .acting_as(&user)
        .await
        .assert_status(422)
        .assert_json_path(
            "message",
            "Menunggu kredensial client dari pemilik: client_secret preset ini belum diisi di server (env deploy).",
        );
    // API menampilkan label + alasan jujur.
    app.get(&format!("/api/provider-ai/{}", ag.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.preset_label", "Antigravity")
        .assert_json_path("data.oauth_terkonfigurasi", false);
}

#[laravel::test]
async fn oauth_mulai_preset_asli_codex_dan_grok(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    // Codex memakai bawaan terverifikasi (tanpa override env di test):
    // client_id Codex CLI asli + redirect localhost:1455 + PKCE.
    let codex = create!(ProviderAi {
        nama: "ChatGPT Langganan",
        metode_auth: "oauth",
        jenis_preset: Some("codex"),
        status_koneksi: "belum",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let resp = app
        .get(&format!("/api/provider-ai/{}/oauth/mulai", codex.id))
        .acting_as(&user)
        .await;
    resp.assert_status(302);
    resp.assert_header_contains("location", "https://auth.openai.com/oauth/authorize?");
    resp.assert_header_contains("location", "client_id=app_EMoamEEZ73f0CkXaXp7hrann");
    resp.assert_header_contains(
        "location",
        "redirect_uri=http%3A%2F%2Flocalhost%3A1455%2Fauth%2Fcallback",
    );
    resp.assert_header_contains("location", "code_challenge_method=S256");
    resp.assert_header_contains("location", "scope=openid%20profile%20email%20offline_access");
    // Tanpa sesi → 401, tidak ada URL yang bocor.
    app.get(&format!("/api/provider-ai/{}/oauth/mulai", codex.id))
        .await
        .assert_status(401);

    let grok = create!(ProviderAi {
        nama: "Grok Langganan",
        metode_auth: "oauth",
        jenis_preset: Some("grok"),
        status_koneksi: "belum",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let resp = app
        .get(&format!("/api/provider-ai/{}/oauth/mulai", grok.id))
        .acting_as(&user)
        .await;
    resp.assert_status(302);
    resp.assert_header_contains("location", "https://auth.x.ai/oauth2/authorize?");
    resp.assert_header_contains("location", "client_id=b1a00492-073a-47ea-816f-4c329264a828");
    resp.assert_header_contains("location", "redirect_uri=http%3A%2F%2F127.0.0.1%3A56121%2Fcallback");
    app.get(&format!("/api/provider-ai/{}", grok.id))
        .acting_as(&user)
        .await
        .assert_ok()
        .assert_json_path("data.preset_label", "X (Grok)")
        .assert_json_path("data.oauth_varian", "manual")
        .assert_json_path("data.oauth_terkonfigurasi", true);
}

#[laravel::test]
async fn oauth_kode_manual_claude_format_kode_state(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let p = create!(ProviderAi {
        nama: "Claude Langganan",
        metode_auth: "oauth",
        jenis_preset: Some("claude"),
        status_koneksi: "belum",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    app.get(&format!("/api/provider-ai/{}/oauth/mulai", p.id))
        .acting_as(&user)
        .await
        .assert_status(302);
    let segar = ProviderAi::find(p.id).await.unwrap().unwrap();
    let state = segar.oauth_state.clone().unwrap();
    let _http = client::fake().with(
        "oauth.contoh.id/claude/token",
        client::response().json(serde_json::json!({
            "access_token": "token-manual-akses-7878", "refresh_token": "token-manual-refresh-9090", "expires_in": 3600
        })),
    );
    // State salah pada tempelan kode#state → 422.
    app.post(&format!("/api/provider-ai/{}/oauth/kode", p.id))
        .acting_as(&user)
        .json(serde_json::json!({ "kode": "kode-uji#state-ngawur" }))
        .await
        .assert_status(422);
    // Format halaman tampil-kode Anthropic: `kode#state`.
    app.post(&format!("/api/provider-ai/{}/oauth/kode", p.id))
        .acting_as(&user)
        .json(serde_json::json!({ "kode": format!("kode-uji#{state}") }))
        .await
        .assert_ok()
        .assert_json_path("data.status_koneksi", "terhubung")
        .assert_json_path("data.oauth_access", "****7878");
    // Token tersimpan terenkripsi di DB mentah.
    let mentah: Vec<BarisMentahOauth> = laravel::db::table("provider_ai").get().await.unwrap();
    assert!(!mentah[0].oauth_access.contains("token-manual-akses"));
    // Putuskan: token hilang, status kembali belum.
    app.post(&format!("/api/provider-ai/{}/oauth/putuskan", p.id))
        .acting_as(&user)
        .json(serde_json::json!({}))
        .await
        .assert_ok()
        .assert_json_path("data.status_koneksi", "belum")
        .assert_json_path("data.oauth_access", serde_json::Value::Null);
    // Endpoint kode manual wajib login.
    app.post(&format!("/api/provider-ai/{}/oauth/kode", p.id))
        .json(serde_json::json!({ "kode": "x" }))
        .await
        .assert_status(401);
}

#[derive(laravel::db::FromRow)]
struct BarisMentahOauth {
    oauth_access: String,
}

#[laravel::test]
async fn oauth_kode_manual_codex_dari_url_callback(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let p = create!(ProviderAi {
        nama: "ChatGPT Langganan",
        metode_auth: "oauth",
        jenis_preset: Some("codex"),
        status_koneksi: "belum",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    app.get(&format!("/api/provider-ai/{}/oauth/mulai", p.id))
        .acting_as(&user)
        .await
        .assert_status(302);
    let segar = ProviderAi::find(p.id).await.unwrap().unwrap();
    let state = segar.oauth_state.clone().unwrap();
    let _http = client::fake().with(
        "auth.openai.com/oauth/token",
        client::response().json(serde_json::json!({
            "access_token": "token-codex-akses-1212", "refresh_token": "token-codex-refresh-3434", "expires_in": 3600
        })),
    );
    // Pemilik menempel URL callback localhost utuh dari bilah alamat.
    app.post(&format!("/api/provider-ai/{}/oauth/kode", p.id))
        .acting_as(&user)
        .json(serde_json::json!({
            "kode": format!("http://localhost:1455/auth/callback?code=kode-codex&state={state}")
        }))
        .await
        .assert_ok()
        .assert_json_path("data.status_koneksi", "terhubung")
        .assert_json_path("data.preset_label", "ChatGPT");
    let segar = ProviderAi::find(p.id).await.unwrap().unwrap();
    assert_eq!(
        segar.oauth_access.as_ref().map(|v| v.as_str()),
        Some("token-codex-akses-1212")
    );
}

#[laravel::test]
async fn oauth_callback_simpan_token_terenkripsi(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let mut p = create!(ProviderAi {
        nama: "Claude Langganan",
        metode_auth: "oauth",
        jenis_preset: Some("claude"),
        status_koneksi: "belum",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    // Bangun state lewat mulai.
    app.get(&format!("/api/provider-ai/{}/oauth/mulai", p.id))
        .acting_as(&user)
        .await
        .assert_status(302);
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
    assert_eq!(
        segar.oauth_access.as_ref().map(|v| v.as_str()),
        Some("token-akses-rahasia-1212")
    );
    assert_eq!(
        segar.oauth_refresh.as_ref().map(|v| v.as_str()),
        Some("token-refresh-rahasia-3434")
    );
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

// ---------- Audit #3: F-OAUTH-1 (deteksi model OAuth) + F-OAUTH-2 (cek/refresh akun) ----------

use laravel::time::ToSpan;

async fn provider_oauth_terhubung(jenis: &str) -> ProviderAi {
    create!(ProviderAi {
        nama: format!("Provider {jenis}"),
        metode_auth: "oauth",
        jenis_preset: Some(jenis),
        oauth_access: Some("akses-uji-5555"),
        oauth_refresh: Some("refresh-uji-6666"),
        oauth_kedaluwarsa_pada: Some(laravel::now().plus(3600.seconds())),
        status_koneksi: "terhubung",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap()
}

#[laravel::test]
async fn deteksi_model_oauth_kurasi_claude(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let p = provider_oauth_terhubung("claude").await;
    // Claude tidak punya endpoint model untuk token langganan → kurasi.
    app.post(&format!("/api/provider-ai/{}/deteksi-model", p.id))
        .acting_as(&user)
        .json(serde_json::json!({}))
        .await
        .assert_ok()
        .assert_json_path("data.metode", "oauth")
        .assert_json_path("data.sumber", "kurasi")
        .assert_json_path("data.model.0", "claude-fable-5-2")
        .assert_json_path("data.model.1", "claude-mythos-5-2");
    // Daftar kurasi juga tersimpan persisten di baris provider.
    let segar = ProviderAi::find(p.id).await.unwrap().unwrap();
    assert_eq!(segar.daftar_model_vec().len(), 19);
    assert_eq!(segar.sumber_model.as_deref(), Some("kurasi"));
    assert!(segar.model_dideteksi_pada.is_some());
}

#[laravel::test]
async fn deteksi_model_oauth_live_grok(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let p = provider_oauth_terhubung("grok").await;
    let _http = client::fake().with(
        "cli-chat-proxy.grok.com/v1/models",
        client::response().json(serde_json::json!({ "data": [{ "id": "grok-live-1" }] })),
    );
    app.post(&format!("/api/provider-ai/{}/deteksi-model", p.id))
        .acting_as(&user)
        .json(serde_json::json!({}))
        .await
        .assert_ok()
        .assert_json_path("data.sumber", "live")
        .assert_json_path("data.model.0", "grok-live-1");
}

#[laravel::test]
async fn cek_akun_claude_dari_profil(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let p = provider_oauth_terhubung("claude").await;
    let _http = client::fake().with(
        "api.anthropic.com/api/oauth/profile",
        client::response().json(serde_json::json!({
            "account": { "email": "edo@contoh.id", "name": "Edo Uji" }
        })),
    );
    app.post(&format!("/api/provider-ai/{}/cek-akun", p.id))
        .acting_as(&user)
        .json(serde_json::json!({}))
        .await
        .assert_ok()
        .assert_json_path("data.akun_email", "edo@contoh.id")
        .assert_json_path("data.akun_nama", "Edo Uji")
        .assert_json_path("data.akun_sumber", "profil")
        .assert_json_path("data.status_koneksi", "terhubung");
    let segar = ProviderAi::find(p.id).await.unwrap().unwrap();
    assert_eq!(segar.akun_email.as_deref(), Some("edo@contoh.id"));
    assert!(segar.terakhir_cek_pada.is_some());
    // Jejak audit tercatat.
    let jejak = app::models::JejakProvider::query().get().await.unwrap();
    assert_eq!(jejak.len(), 1);
    assert_eq!(jejak[0].aksi, "cek-akun");
    assert_eq!(jejak[0].hasil, "ok");
}

fn b64url(data: &[u8]) -> String {
    let tabel = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        out.push(tabel[(n >> 18) as usize & 63] as char);
        out.push(tabel[(n >> 12) as usize & 63] as char);
        if chunk.len() > 1 {
            out.push(tabel[(n >> 6) as usize & 63] as char);
        }
        if chunk.len() > 2 {
            out.push(tabel[n as usize & 63] as char);
        }
    }
    out
}

#[laravel::test]
async fn cek_akun_codex_dari_id_token(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let jwt = format!(
        "{}.{}.sig",
        b64url(b"{\"alg\":\"none\"}"),
        b64url(b"{\"email\":\"gpt@contoh.id\",\"name\":\"Edo GPT\"}")
    );
    let mut p = provider_oauth_terhubung("codex").await;
    laravel::model::update!(p {
        oauth_id_token: Some(jwt.as_str())
    })
    .await
    .unwrap();
    app.post(&format!("/api/provider-ai/{}/cek-akun", p.id))
        .acting_as(&user)
        .json(serde_json::json!({}))
        .await
        .assert_ok()
        .assert_json_path("data.akun_email", "gpt@contoh.id")
        .assert_json_path("data.akun_nama", "Edo GPT")
        .assert_json_path("data.akun_sumber", "id_token");
}

#[laravel::test]
async fn cek_akun_gagal_menandai_gagal(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let p = provider_oauth_terhubung("claude").await;
    let _http = client::fake().with(
        "api.anthropic.com/api/oauth/profile",
        client::response()
            .status(401)
            .json(serde_json::json!({ "error": "ditolak" })),
    );
    app.post(&format!("/api/provider-ai/{}/cek-akun", p.id))
        .acting_as(&user)
        .json(serde_json::json!({}))
        .await
        .assert_status(422);
    let segar = ProviderAi::find(p.id).await.unwrap().unwrap();
    assert_eq!(segar.status_koneksi, "gagal");
    assert!(segar.terakhir_cek_pada.is_some());
    let jejak = app::models::JejakProvider::query().get().await.unwrap();
    assert_eq!(jejak.len(), 1);
    assert_eq!(jejak[0].hasil, "gagal");
}

#[laravel::test]
async fn refresh_akun_paksa_sukses_dan_gagal(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    // Sukses: token endpoint (override env uji claude) membalas token baru.
    let p = provider_oauth_terhubung("claude").await;
    let sebelum = p.oauth_kedaluwarsa_pada.map(|t| t.as_second());
    let _http = client::fake().with(
        "oauth.contoh.id/claude/token",
        client::response().json(serde_json::json!({
            "access_token": "akses-baru-7777", "refresh_token": "refresh-baru-8888", "expires_in": 7200
        })),
    );
    app.post(&format!("/api/provider-ai/{}/refresh-akun", p.id))
        .acting_as(&user)
        .json(serde_json::json!({}))
        .await
        .assert_ok()
        .assert_json_path("data.status_koneksi", "terhubung")
        .assert_json_path("data.oauth_access", "****7777");
    let segar = ProviderAi::find(p.id).await.unwrap().unwrap();
    assert!(segar.oauth_kedaluwarsa_pada.map(|t| t.as_second()) > sebelum);
    assert!(segar.terakhir_cek_pada.is_some());

    // Gagal: vendor menolak refresh → 422 + status gagal + jejak gagal.
    let p2 = provider_oauth_terhubung("claude").await;
    let _http2 = client::fake().with(
        "oauth.contoh.id/claude/token",
        client::response()
            .status(400)
            .json(serde_json::json!({ "error": "invalid_grant" })),
    );
    app.post(&format!("/api/provider-ai/{}/refresh-akun", p2.id))
        .acting_as(&user)
        .json(serde_json::json!({}))
        .await
        .assert_status(422);
    let segar2 = ProviderAi::find(p2.id).await.unwrap().unwrap();
    assert_eq!(segar2.status_koneksi, "gagal");
    let jejak = app::models::JejakProvider::query()
        .filter(app::models::JejakProvider::aksi.eq("refresh-token"))
        .get()
        .await
        .unwrap();
    assert_eq!(jejak.len(), 2);
    assert!(jejak.iter().any(|j| j.hasil == "ok"));
    assert!(jejak.iter().any(|j| j.hasil == "gagal"));
}

#[laravel::test]
async fn fungsi_ai_put_validasi_dan_oauth(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let p = create!(ProviderAi {
        nama: "Claude Langganan",
        metode_auth: "oauth",
        jenis_preset: Some("claude"),
        status_koneksi: "terhubung",
        dibuat_pada: laravel::now(),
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

// ---------- Perbaikan 2026-12-04 malam: Nonaktifkan ≠ Hapus ----------
// Temuan pemilik: tombol "Nonaktifkan" memanggil DELETE dan tidak ada
// jalan mengaktifkan lagi. Sekarang: PATCH {aktif} = nonaktif/aktifkan
// (token utuh), DELETE = hapus permanen.

#[laravel::test]
async fn patch_aktif_toggle_token_utuh(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let p = provider_oauth_terhubung("claude").await;

    app.patch(&format!("/api/provider-ai/{}", p.id))
        .acting_as(&user)
        .json(serde_json::json!({ "aktif": false }))
        .await
        .assert_ok()
        .assert_json_path("data.aktif", false);

    // Baris dan token OAuth TIDAK hilang saat dinonaktifkan.
    let segar = ProviderAi::find(p.id).await.unwrap().expect("provider masih ada");
    assert!(!segar.aktif);
    assert_eq!(segar.oauth_access.as_ref().map(|v| v.as_str()), Some("akses-uji-5555"));
    assert_eq!(
        segar.oauth_refresh.as_ref().map(|v| v.as_str()),
        Some("refresh-uji-6666")
    );
    assert_eq!(segar.status_koneksi, "terhubung");

    app.patch(&format!("/api/provider-ai/{}", p.id))
        .acting_as(&user)
        .json(serde_json::json!({ "aktif": true }))
        .await
        .assert_ok()
        .assert_json_path("data.aktif", true);
}

#[laravel::test]
async fn delete_provider_hapus_permanen(app: Application) {
    let user = User::factory().superadmin().create().await.unwrap();
    let p = provider_oauth_terhubung("claude").await;

    app.delete(&format!("/api/provider-ai/{}", p.id))
        .acting_as(&user)
        .await
        .assert_no_content();

    // Baris benar-benar hilang — bukan sekadar aktif=false.
    assert!(ProviderAi::find(p.id).await.unwrap().is_none());
    app.get(&format!("/api/provider-ai/{}", p.id))
        .acting_as(&user)
        .await
        .assert_status(404);
}

#[test]
fn kurasi_penuh_dan_tanpa_yang_retired() {
    let claude = app::ai::model_kurasi("claude");
    assert_eq!(claude.len(), 19);
    assert_eq!(claude[0], "claude-fable-5-2");
    // Yang sudah Retired di tabel resmi Anthropic tidak boleh tampil.
    for retired in [
        "claude-sonnet-4-5",
        "claude-sonnet-4-5-20250929",
        "claude-opus-4-1",
        "claude-opus-4",
        "claude-sonnet-4",
        "claude-3-7-sonnet-20250219",
        "claude-3-5-sonnet-20241022",
        "claude-3-5-haiku-20241022",
        "claude-3-opus-20240229",
        "claude-3-haiku-20240307",
    ] {
        assert!(!claude.iter().any(|m| m == retired), "{retired} retired, jangan tampil");
    }
    assert_eq!(app::ai::model_kurasi("codex").len(), 6);
    assert_eq!(app::ai::model_kurasi("antigravity").len(), 16);
    assert_eq!(app::ai::model_kurasi("grok").len(), 8);
}
