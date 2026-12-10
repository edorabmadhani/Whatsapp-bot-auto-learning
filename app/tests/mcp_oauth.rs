use laravel::model::{create, update};
use laravel::testing::prelude::*;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use app::models::{JejakMcp, OauthKlien, OauthToken, User};

const REDIRECT: &str = "http://localhost:9999/callback";
const VERIFIER: &str = "verifier-uji-yang-cukup-panjang-untuk-pkce-1234567890";

fn base64url(data: &[u8]) -> String {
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

fn tantangan() -> String {
    base64url(&Sha256::digest(VERIFIER.as_bytes()))
}

async fn superadmin() -> User {
    let mut user = User::factory().superadmin().create().await.unwrap();
    update!(user {
        email: "pemilik@contoh.id"
    })
    .await
    .unwrap();
    user
}

async fn daftar_klien(app: &Application, scope: &str) -> String {
    let response = app
        .post("/oauth/register")
        .json(json!({
            "client_name": "Klien Uji",
            "redirect_uris": [REDIRECT],
            "scope": scope,
        }))
        .await;
    response.assert_created();
    response.json()["client_id"].as_str().unwrap().to_owned()
}

fn url_otorisasi(client_id: &str, scope: &str) -> String {
    format!(
        "/oauth/authorize?response_type=code&client_id={client_id}&redirect_uri={REDIRECT}&scope={}&state=xyz&code_challenge={}&code_challenge_method=S256",
        scope.replace(' ', "%20"),
        tantangan()
    )
}

/// Selesaikan alur sampai dapat (access_token, refresh_token): authorize
/// menaruh pending di sesi uji, keputusan disemai lewat with_session —
/// keduanya menjalankan handler asli.
async fn hubungkan(app: &Application, user: &User, scope: &str) -> (String, String, String) {
    let client_id = daftar_klien(app, scope).await;

    let awal = app.get(&url_otorisasi(&client_id, scope)).acting_as(user).await;
    awal.assert_redirect_to("/persetujuan-mcp");
    awal.assert_session_present("oauth_persetujuan_mcp");

    let klien = OauthKlien::first_where(OauthKlien::client_id.eq(client_id.as_str()))
        .await
        .unwrap()
        .unwrap();
    let pending = json!({
        "klien_id": klien.id,
        "client_id": client_id,
        "nama_klien": "Klien Uji",
        "redirect_uri": REDIRECT,
        "cakupan": scope,
        "state": "xyz",
        "code_challenge": tantangan(),
        "user_id": user.id,
    })
    .to_string();

    let putusan = app
        .post("/api/oauth/keputusan")
        .acting_as(user)
        .with_session(json!({ "oauth_persetujuan_mcp": pending }))
        .json(json!({ "setuju": true }))
        .await;
    putusan.assert_ok();
    let redirect = putusan.json()["data"]["redirect"].as_str().unwrap().to_owned();
    let kode = redirect
        .split("code=")
        .nth(1)
        .and_then(|s| s.split('&').next())
        .unwrap()
        .to_owned();

    let token_resp = app
        .post("/oauth/token")
        .form([
            ("grant_type", "authorization_code"),
            ("code", kode.as_str()),
            ("redirect_uri", REDIRECT),
            ("client_id", client_id.as_str()),
            ("code_verifier", VERIFIER),
        ])
        .await;
    token_resp.assert_ok();
    let body = token_resp.json();
    (
        body["access_token"].as_str().unwrap().to_owned(),
        body["refresh_token"].as_str().unwrap().to_owned(),
        client_id,
    )
}

async fn rpc(app: &Application, token: &str, body: Value) -> laravel::testing::TestResponse {
    app.post("/mcp")
        .header("authorization", &format!("Bearer {token}"))
        .json(body)
        .await
}

async fn panggil(app: &Application, token: &str, nama: &str, arg: Value) -> Value {
    let resp = rpc(
        app,
        token,
        json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": { "name": nama, "arguments": arg } }),
    )
    .await;
    resp.assert_ok();
    resp.json()
}

#[laravel::test]
async fn discovery_lengkap(app: Application) {
    let r = app.get("/.well-known/oauth-authorization-server").await;
    r.assert_ok();
    let body = r.json();
    assert!(
        body["authorization_endpoint"]
            .as_str()
            .unwrap()
            .ends_with("/oauth/authorize")
    );
    assert!(body["token_endpoint"].as_str().unwrap().ends_with("/oauth/token"));
    assert!(
        body["registration_endpoint"]
            .as_str()
            .unwrap()
            .ends_with("/oauth/register")
    );
    assert_eq!(body["code_challenge_methods_supported"], json!(["S256"]));

    let r = app.get("/.well-known/oauth-protected-resource").await;
    r.assert_ok();
    let body = r.json();
    assert!(body["resource"].as_str().unwrap().ends_with("/mcp"));
    assert_eq!(
        body["scopes_supported"],
        json!(["mcp:baca", "mcp:tulis", "mcp:hapus", "mcp:admin"])
    );
}

#[laravel::test]
async fn register_menolak_redirect_http_non_loopback(app: Application) {
    let r = app
        .post("/oauth/register")
        .json(json!({ "client_name": "Jahat", "redirect_uris": ["http://contoh.id/curi"] }))
        .await;
    r.assert_status(400);
    assert_eq!(r.json()["error"], json!("invalid_redirect_uri"));
}

#[laravel::test]
async fn authorize_tanpa_login_diarahkan_ke_google(app: Application) {
    let client_id = daftar_klien(&app, "mcp:baca").await;
    let r = app.get(&url_otorisasi(&client_id, "mcp:baca")).await;
    r.assert_redirect();
}

#[laravel::test]
async fn authorize_menolak_pkce_plain_dan_redirect_asing(app: Application) {
    let user = superadmin().await;
    let client_id = daftar_klien(&app, "mcp:baca").await;

    // code_challenge_method hilang (plain) -> redirect error ke redirect_uri sah.
    let url = format!(
        "/oauth/authorize?response_type=code&client_id={client_id}&redirect_uri={REDIRECT}&code_challenge={}",
        tantangan()
    );
    let r = app.get(&url).acting_as(&user).await;
    r.assert_redirect();
    let lokasi = r.header("location").unwrap().to_owned();
    assert!(lokasi.contains("error=invalid_request"), "{lokasi}");

    // redirect_uri tidak terdaftar -> halaman galat, BUKAN redirect.
    let url = format!(
        "/oauth/authorize?response_type=code&client_id={client_id}&redirect_uri=http://localhost:9999/lain&code_challenge={}&code_challenge_method=S256",
        tantangan()
    );
    let r = app.get(&url).acting_as(&user).await;
    r.assert_status(400);
}

#[laravel::test]
async fn alur_penuh_sampai_tools_call(app: Application) {
    let user = superadmin().await;
    let (akses, _refresh, _cid) = hubungkan(&app, &user, "mcp:baca mcp:tulis mcp:hapus").await;

    let body = panggil(&app, &akses, "ringkasan", json!({})).await;
    assert!(body["result"]["content"][0]["text"].is_string(), "{body}");

    // Jejak tercatat atas nama klien OAuth.
    let jejak = JejakMcp::query().get().await.unwrap();
    assert!(
        jejak.iter().any(|j| j.tool == "ringkasan"
            && j.hasil == "ok"
            && j.nama_token == "OAuth: Klien Uji"
            && j.oauth_token_id.is_some()),
        "jejak OAuth harus tercatat"
    );
}

#[laravel::test]
async fn verifier_salah_ditolak(app: Application) {
    let user = superadmin().await;
    let client_id = daftar_klien(&app, "mcp:baca").await;
    let awal = app.get(&url_otorisasi(&client_id, "mcp:baca")).acting_as(&user).await;
    awal.assert_redirect_to("/persetujuan-mcp");
    let klien = OauthKlien::first_where(OauthKlien::client_id.eq(client_id.as_str()))
        .await
        .unwrap()
        .unwrap();
    let pending = json!({
        "klien_id": klien.id, "client_id": client_id, "nama_klien": "Klien Uji",
        "redirect_uri": REDIRECT, "cakupan": "mcp:baca", "state": "xyz",
        "code_challenge": tantangan(), "user_id": user.id,
    })
    .to_string();
    let putusan = app
        .post("/api/oauth/keputusan")
        .acting_as(&user)
        .with_session(json!({ "oauth_persetujuan_mcp": pending }))
        .json(json!({ "setuju": true }))
        .await;
    let redirect = putusan.json()["data"]["redirect"].as_str().unwrap().to_owned();
    let kode = redirect
        .split("code=")
        .nth(1)
        .unwrap()
        .split('&')
        .next()
        .unwrap()
        .to_owned();

    let r = app
        .post("/oauth/token")
        .form([
            ("grant_type", "authorization_code"),
            ("code", kode.as_str()),
            ("redirect_uri", REDIRECT),
            ("client_id", client_id.as_str()),
            ("code_verifier", "verifier-yang-salah-total"),
        ])
        .await;
    r.assert_status(400);
    assert_eq!(r.json()["error"], json!("invalid_grant"));
}

#[laravel::test]
async fn cakupan_ditegakkan_per_tingkat(app: Application) {
    let user = superadmin().await;
    let usaha = create!(app::models::Usaha {
        nama: "Usaha Cakupan",
        slug: "usaha-cakupan",
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();

    // Token baca saja: tool tulis & hapus ditolak -32001 + jejak gagal.
    let (akses_baca, _, _) = hubungkan(&app, &user, "mcp:baca").await;
    let body = panggil(
        &app,
        &akses_baca,
        "tambah_bank",
        json!({ "usaha_id": usaha.id, "pemicu": "x", "jawaban": "y", "alasan": "uji" }),
    )
    .await;
    assert_eq!(body["error"]["code"], json!(-32001), "{body}");
    assert!(body["error"]["message"].as_str().unwrap().contains("mcp:tulis"));
    let body = panggil(
        &app,
        &akses_baca,
        "hapus_bank",
        json!({ "bank_id": 1, "alasan": "uji" }),
    )
    .await;
    assert_eq!(body["error"]["code"], json!(-32001), "{body}");
    assert!(body["error"]["message"].as_str().unwrap().contains("mcp:hapus"));

    // Token tulis: boleh tambah, tidak boleh hapus.
    let (akses_tulis, _, _) = hubungkan(&app, &user, "mcp:baca mcp:tulis").await;
    let body = panggil(
        &app,
        &akses_tulis,
        "tambah_bank",
        json!({ "usaha_id": usaha.id, "pemicu": "harga", "jawaban": "Rp10", "alasan": "uji tulis" }),
    )
    .await;
    assert!(body["result"].is_object(), "{body}");
    let bank = app::models::BankJawaban::query().first().await.unwrap().unwrap();
    let body = panggil(
        &app,
        &akses_tulis,
        "hapus_bank",
        json!({ "bank_id": bank.id, "alasan": "uji" }),
    )
    .await;
    assert_eq!(body["error"]["code"], json!(-32001), "{body}");

    // Token hapus (mencakup tulis+baca): boleh hapus.
    let (akses_hapus, _, _) = hubungkan(&app, &user, "mcp:hapus").await;
    let body = panggil(
        &app,
        &akses_hapus,
        "hapus_bank",
        json!({ "bank_id": bank.id, "alasan": "uji hapus" }),
    )
    .await;
    assert!(body["result"].is_object(), "{body}");
    assert!(app::models::BankJawaban::find(bank.id).await.unwrap().is_none());
}

#[laravel::test]
async fn refresh_berotasi_dan_token_lama_mati(app: Application) {
    let user = superadmin().await;
    let (akses, refresh, _) = hubungkan(&app, &user, "mcp:baca").await;

    let r = app
        .post("/oauth/token")
        .form([("grant_type", "refresh_token"), ("refresh_token", refresh.as_str())])
        .await;
    r.assert_ok();
    let body = r.json();
    let akses2 = body["access_token"].as_str().unwrap().to_owned();
    assert_ne!(akses, akses2);

    // Refresh lama tidak bisa dipakai dua kali.
    let r = app
        .post("/oauth/token")
        .form([("grant_type", "refresh_token"), ("refresh_token", refresh.as_str())])
        .await;
    r.assert_status(400);

    // Akses lama ikut mati karena barisnya dicabut saat rotasi.
    rpc(
        &app,
        &akses,
        json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {} }),
    )
    .await
    .assert_status(401);
}

#[laravel::test]
async fn token_dicabut_ditolak_dan_kode_kedaluwarsa(app: Application) {
    let user = superadmin().await;
    let (akses, _, _) = hubungkan(&app, &user, "mcp:baca").await;

    // Cabut lewat API panel -> akses langsung mati.
    let token_row = OauthToken::query().first().await.unwrap().unwrap();
    app.delete(&format!("/api/oauth/token/{}", token_row.id))
        .acting_as(&user)
        .await
        .assert_no_content();
    rpc(
        &app,
        &akses,
        json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }),
    )
    .await
    .assert_status(401);

    // Kode kedaluwarsa: buat kode lalu mundurkan waktu lewat travel tidak
    // tersedia untuk timestamp DB; buat langsung baris kode kedaluwarsa.
    let klien = create!(OauthKlien {
        client_id: "klien-kedaluwarsa",
        nama: "Kedaluwarsa",
        redirect_uris: "[\"http://localhost:9999/callback\"]",
        cakupan: "mcp:baca",
        terlindungi: false,
        dibuat_pada: laravel::now(),
    })
    .await
    .unwrap();
    let kode = "kode-kedaluwarsa-uji";
    create!(app::models::OauthKode {
        kode_hash: app::models::hash_token(kode),
        klien_id: klien.id,
        user_id: user.id,
        redirect_uri: REDIRECT,
        cakupan: "mcp:baca",
        code_challenge: tantangan().as_str(),
        kedaluwarsa_pada: app::models::percakapan::dari_epoch(laravel::now().timestamp().as_second() - 60),
    })
    .await
    .unwrap();
    let r = app
        .post("/oauth/token")
        .form([
            ("grant_type", "authorization_code"),
            ("code", kode),
            ("redirect_uri", REDIRECT),
            ("client_id", "klien-kedaluwarsa"),
            ("code_verifier", VERIFIER),
        ])
        .await;
    r.assert_status(400);
    assert_eq!(r.json()["error"], json!("invalid_grant"));
}

#[laravel::test]
async fn register_body_rusak_json_bukan_redirect(app: Application) {
    // Body kosong / bukan JSON: RFC 7591 menuntut 400 JSON, BUKAN 302
    // (temuan audit: Valid<> framework membalas redirect untuk rute web).
    let r = app
        .post("/oauth/register")
        .form([("grant_types", "authorization_code")])
        .await;
    r.assert_status(400);
    assert_eq!(r.json()["error"], json!("invalid_client_metadata"));

    // JSON valid tapi redirect_uris hilang.
    let r = app
        .post("/oauth/register")
        .json(json!({ "client_name": "Tanpa Redirect" }))
        .await;
    r.assert_status(400);
    assert_eq!(r.json()["error"], json!("invalid_redirect_uri"));

    // grant_types asing -> invalid_client_metadata.
    let r = app
        .post("/oauth/register")
        .json(json!({ "redirect_uris": [REDIRECT], "grant_types": ["client_credentials"] }))
        .await;
    r.assert_status(400);
    assert_eq!(r.json()["error"], json!("invalid_client_metadata"));
}

#[laravel::test]
async fn register_dibatasi_per_ip(app: Application) {
    // 10 registrasi per jam per IP lolos; yang ke-11 kena 429 JSON.
    for i in 0..10 {
        let r = app
            .post("/oauth/register")
            .json(json!({ "client_name": format!("Klien {i}"), "redirect_uris": [REDIRECT] }))
            .await;
        r.assert_created();
    }
    let r = app
        .post("/oauth/register")
        .json(json!({ "client_name": "Klien 11", "redirect_uris": [REDIRECT] }))
        .await;
    r.assert_status(429);
    assert_eq!(r.json()["error"], json!("rate_limited"));
}

#[laravel::test]
async fn refresh_dipakai_ulang_mencabut_seluruh_rumpun(app: Application) {
    let user = superadmin().await;
    let (_akses, refresh, _) = hubungkan(&app, &user, "mcp:baca").await;

    // Rotasi normal: refresh lama -> pasangan baru.
    let r = app
        .post("/oauth/token")
        .form([("grant_type", "refresh_token"), ("refresh_token", refresh.as_str())])
        .await;
    r.assert_ok();
    let akses2 = r.json()["access_token"].as_str().unwrap().to_owned();

    // Pasangan baru bekerja.
    rpc(
        &app,
        &akses2,
        json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {} }),
    )
    .await
    .assert_ok();

    // Refresh LAMA dipakai ulang -> terdeteksi: seluruh rumpun mati.
    let r = app
        .post("/oauth/token")
        .form([("grant_type", "refresh_token"), ("refresh_token", refresh.as_str())])
        .await;
    r.assert_status(400);
    rpc(
        &app,
        &akses2,
        json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list", "params": {} }),
    )
    .await
    .assert_status(401);

    // Peringatan tercatat di Log Error (sumber mcp).
    let log = app::models::LogError::query().get().await.unwrap();
    assert!(
        log.iter().any(|l| l.sumber == "mcp" && l.level == "peringatan"),
        "deteksi pemakaian ulang harus tercatat di log_error"
    );
}

async fn buat_token_statis(app: &Application, user: &User, cakupan: &str) -> (u64, String) {
    let r = app
        .post("/api/mcp/token")
        .acting_as(user)
        .json(json!({ "nama": "token-uji-cabut", "cakupan": cakupan }))
        .await;
    r.assert_created();
    let body = r.json();
    (
        body["data"]["id"].as_u64().unwrap(),
        body["data"]["token"].as_str().unwrap().to_owned(),
    )
}

#[laravel::test]
async fn cabut_kredensial_butuh_admin_non_eskalasi_dan_terlindungi(app: Application) {
    let user = superadmin().await;
    let (token_id, _mentah) = buat_token_statis(&app, &user, "baca+ubah").await;

    // 1) OAuth mcp:hapus TANPA mcp:admin -> ditolak menyebut mcp:admin.
    let (akses_hapus, _, _) = hubungkan(&app, &user, "mcp:hapus").await;
    let body = panggil(
        &app,
        &akses_hapus,
        "cabut_token_mcp",
        json!({ "token_id": token_id, "alasan": "rotasi berkala kredensial" }),
    )
    .await;
    assert_eq!(body["error"]["code"], json!(-32001), "{body}");
    assert!(
        body["error"]["message"].as_str().unwrap().contains("mcp:admin"),
        "{body}"
    );

    // 2) Token statis baca+ubah -> juga ditolak (statis tak pernah admin).
    let (_id2, mentah2) = buat_token_statis(&app, &user, "baca+ubah").await;
    let body = panggil(
        &app,
        &mentah2,
        "cabut_token_mcp",
        json!({ "token_id": token_id, "alasan": "rotasi berkala kredensial" }),
    )
    .await;
    assert_eq!(body["error"]["code"], json!(-32001), "{body}");
    assert!(
        body["error"]["message"].as_str().unwrap().contains("mcp:admin"),
        "{body}"
    );

    // 3) Non-eskalasi: pemanggil admin tapi hak data hanya tulis (2)
    //    tidak bisa mencabut token baca+ubah (3).
    let (akses_admin_tulis, _, _) = hubungkan(&app, &user, "mcp:tulis mcp:admin").await;
    let body = panggil(
        &app,
        &akses_admin_tulis,
        "cabut_token_mcp",
        json!({ "token_id": token_id, "alasan": "rotasi berkala kredensial" }),
    )
    .await;
    assert_eq!(body["error"]["code"], json!(-32001), "{body}");
    assert!(
        body["error"]["message"].as_str().unwrap().contains("non-eskalasi"),
        "{body}"
    );

    // 4) Admin + hapus, sasaran terlindungi -> ditolak terlindungi.
    let baris = app::models::TokenMcp::find(token_id).await.unwrap().unwrap();
    let mut baris = baris;
    update!(baris { terlindungi: true }).await.unwrap();
    let (akses_admin, _, _) = hubungkan(&app, &user, "mcp:hapus mcp:admin").await;
    let body = panggil(
        &app,
        &akses_admin,
        "cabut_token_mcp",
        json!({ "token_id": token_id, "alasan": "rotasi berkala kredensial" }),
    )
    .await;
    assert_eq!(body["error"]["code"], json!(-32001), "{body}");
    assert!(
        body["error"]["message"].as_str().unwrap().contains("terlindungi"),
        "{body}"
    );
    let baris = app::models::TokenMcp::find(token_id).await.unwrap().unwrap();
    assert!(baris.dicabut_pada.is_none(), "token terlindungi tidak boleh tercabut");

    // 5) Lepas perlindungan -> admin + hapus berhasil mencabut, dan
    //    pencabutan tercatat di jejak + log_error peringatan.
    let mut baris = baris;
    update!(baris { terlindungi: false }).await.unwrap();
    let body = panggil(
        &app,
        &akses_admin,
        "cabut_token_mcp",
        json!({ "token_id": token_id, "alasan": "rotasi berkala kredensial" }),
    )
    .await;
    assert!(body["result"].is_object(), "{body}");
    let baris = app::models::TokenMcp::find(token_id).await.unwrap().unwrap();
    assert!(baris.dicabut_pada.is_some());
    let jejak = JejakMcp::query().get().await.unwrap();
    assert!(jejak.iter().any(|j| j.tool == "cabut_token_mcp" && j.hasil == "ok"));
    let log = app::models::LogError::query().get().await.unwrap();
    assert!(
        log.iter().any(|l| l.sumber == "mcp" && l.level == "peringatan"),
        "pencabutan lewat MCP harus terlihat di log_error"
    );
}

#[laravel::test]
async fn tanpa_token_ada_petunjuk_discovery(app: Application) {
    let r = app
        .post("/mcp")
        .header("authorization", "Bearer sampah")
        .json(json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }))
        .await;
    r.assert_status(401);
    let www = r.header("www-authenticate").unwrap().to_owned();
    assert!(www.contains("oauth-protected-resource"), "{www}");
}
