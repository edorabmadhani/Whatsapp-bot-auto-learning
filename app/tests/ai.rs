use laravel::http::client;
use laravel::model::{create, update};
use laravel::testing::prelude::*;

use app::models::ProviderAi;
use app::models::percakapan::dari_epoch;
use app::models::{FungsiAi, LogError};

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

// ---------- Fallback model otomatis (panggil_fungsi) ----------

async fn provider_dengan_daftar(daftar: &[&str]) -> ProviderAi {
    let daftar_json = serde_json::to_string(daftar).unwrap();
    create!(ProviderAi {
        nama: "Uji Fallback",
        metode_auth: "api_key",
        base_url: Some("https://fallback.contoh.id/v1"),
        api_key: Some("kunci-uji-1234"),
        daftar_model: Some(daftar_json.as_str()),
        status_koneksi: "belum",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap()
}

async fn atur_fungsi_model(fungsi: &str, provider_id: u64, model: &str) {
    create!(FungsiAi {
        fungsi: fungsi,
        provider_ai_id: Some(provider_id),
        model: Some(model),
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
}

#[laravel::test]
async fn fallback_410_model_berikutnya_berhasil_dan_fungsi_pulih(app: Application) {
    let _ = &app;
    let p = provider_dengan_daftar(&["model-mati", "model-hidup"]).await;
    atur_fungsi_model("siswa", p.id, "model-mati").await;
    let http = client::fake().with("fallback.contoh.id/v1/chat/completions", |req: &client::Request| {
        if req.data()["model"] == "model-mati" {
            client::response()
                .status(410)
                .json(serde_json::json!({ "error": { "message": "model retired" } }))
        } else {
            client::response().json(balasan_chat("Halo dari model hidup"))
        }
    });
    let hasil = app::ai::pemanggil::panggil_fungsi("siswa", &p, "model-mati", "sistem", "halo")
        .await
        .unwrap();
    assert_eq!(hasil, "Halo dari model hidup");
    http.assert_sent_count(2);
    // Fungsi terpulihkan ke model yang bekerja.
    let f = FungsiAi::first_where(FungsiAi::fungsi.eq("siswa"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(f.model.as_deref(), Some("model-hidup"));
    // Pergantian tercatat di log error sebagai peringatan sumber ai.
    let log = LogError::query()
        .filter(LogError::sumber.eq("ai") & LogError::level.eq("peringatan"))
        .first()
        .await
        .unwrap()
        .unwrap();
    assert!(log.pesan.contains("model-mati") && log.pesan.contains("model-hidup"));
    let konteks = log.konteks.unwrap_or_default();
    assert!(
        konteks.contains("\"model_pengganti\":\"model-hidup\""),
        "konteks: {konteks}"
    );
}

#[laravel::test]
async fn fallback_400_model_tidak_dikenal(app: Application) {
    let _ = &app;
    let p = provider_dengan_daftar(&["model-aneh", "model-bagus"]).await;
    atur_fungsi_model("juri", p.id, "model-aneh").await;
    let _http = client::fake().with("fallback.contoh.id/v1/chat/completions", |req: &client::Request| {
        if req.data()["model"] == "model-aneh" {
            client::response()
                .status(400)
                .json(serde_json::json!({ "error": { "code": "model_not_found", "message": "model not found" } }))
        } else {
            client::response().json(balasan_chat("Dinilai"))
        }
    });
    let hasil = app::ai::pemanggil::panggil_fungsi("juri", &p, "model-aneh", "sistem", "nilai")
        .await
        .unwrap();
    assert_eq!(hasil, "Dinilai");
    let f = FungsiAi::first_where(FungsiAi::fungsi.eq("juri"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(f.model.as_deref(), Some("model-bagus"));
}

#[laravel::test]
async fn tanpa_fallback_saat_401_kredensial(app: Application) {
    let _ = &app;
    let p = provider_dengan_daftar(&["model-a", "model-b"]).await;
    atur_fungsi_model("siswa", p.id, "model-a").await;
    let http = client::fake().with("fallback.contoh.id/v1/chat/completions", client::response().status(401));
    let hasil = app::ai::pemanggil::panggil_fungsi("siswa", &p, "model-a", "sistem", "halo").await;
    assert!(hasil.is_err());
    // Kredensial ditolak: TIDAK ada percobaan model lain.
    http.assert_sent_count(1);
    let f = FungsiAi::first_where(FungsiAi::fungsi.eq("siswa"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(f.model.as_deref(), Some("model-a"));
}

#[laravel::test]
async fn tanpa_fallback_saat_429_batas_laju(app: Application) {
    let _ = &app;
    let p = provider_dengan_daftar(&["model-a", "model-b"]).await;
    atur_fungsi_model("siswa", p.id, "model-a").await;
    let http = client::fake().with("fallback.contoh.id/v1/chat/completions", client::response().status(429));
    let hasil = app::ai::pemanggil::panggil_fungsi("siswa", &p, "model-a", "sistem", "halo").await;
    assert!(hasil.is_err());
    http.assert_sent_count(1);
}

#[laravel::test]
async fn galat_5xx_diulangi_sekali_model_yang_sama(app: Application) {
    let _ = &app;
    let p = provider_dengan_daftar(&["model-a", "model-b"]).await;
    atur_fungsi_model("siswa", p.id, "model-a").await;
    let hitungan = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let salinan = hitungan.clone();
    let http = client::fake().with(
        "fallback.contoh.id/v1/chat/completions",
        move |_req: &client::Request| {
            if salinan.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 0 {
                client::response().status(500)
            } else {
                client::response().json(balasan_chat("Pulih sendiri"))
            }
        },
    );
    let hasil = app::ai::pemanggil::panggil_fungsi("siswa", &p, "model-a", "sistem", "halo")
        .await
        .unwrap();
    assert_eq!(hasil, "Pulih sendiri");
    http.assert_sent_count(2);
    // Model tidak diganti: yang berhasil tetap model awal.
    let f = FungsiAi::first_where(FungsiAi::fungsi.eq("siswa"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(f.model.as_deref(), Some("model-a"));
}

#[laravel::test]
async fn semua_model_mati_galat_jujur_menyebut_percobaan(app: Application) {
    let _ = &app;
    let p = provider_dengan_daftar(&["model-a", "model-b"]).await;
    atur_fungsi_model("siswa", p.id, "model-a").await;
    let http = client::fake().with("fallback.contoh.id/v1/chat/completions", client::response().status(410));
    let e = app::ai::pemanggil::panggil_fungsi("siswa", &p, "model-a", "sistem", "halo")
        .await
        .unwrap_err();
    assert!(e.pesan.contains("2 model dicoba"), "pesan: {}", e.pesan);
    assert!(
        e.pesan.contains("model-a") && e.pesan.contains("model-b"),
        "pesan: {}",
        e.pesan
    );
    http.assert_sent_count(2);
    // Fungsi tidak berubah: tidak ada model yang terbukti bekerja.
    let f = FungsiAi::first_where(FungsiAi::fungsi.eq("siswa"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(f.model.as_deref(), Some("model-a"));
}
