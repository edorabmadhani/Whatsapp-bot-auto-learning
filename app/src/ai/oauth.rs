//! Alur OAuth preset langganan: mulai (authorize URL + PKCE), callback
//! server, penukaran KODE MANUAL (varian resmi vendor yang client-nya
//! hanya menerima redirect halaman-tampil-kode/localhost), dan refresh
//! sebelum panggilan AI. Parameter per preset: slot env `WABOT_OAUTH_<PRESET>_*`.

use laravel::http::client;
use laravel::model::update;
use laravel::time::ToSpan;
use sha2::{Digest, Sha256};

use super::{GalatAi, preset};
use crate::models::ProviderAi;
use crate::models::percakapan::dari_epoch;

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

pub fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn url_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => {
                let hex = std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("");
                if let Ok(v) = u8::from_str_radix(hex, 16) {
                    out.push(v);
                    i += 3;
                    continue;
                }
                out.push(b[i]);
                i += 1;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Redirect efektif preset: URI terdaftar vendor (varian manual) atau
/// callback server WaBotLearning.
pub fn redirect_efektif(cfg: &super::PresetOAuth, jenis: &str) -> String {
    cfg.redirect_uri
        .clone()
        .unwrap_or_else(|| format!("{}/auth/provider/{}/callback", super::app_url(), jenis))
}

/// Bangun URL authorize untuk provider oauth. Galat jelas bila preset
/// belum dikonfigurasi — tidak ada redirect rusak.
pub async fn url_mulai(provider: &mut ProviderAi) -> Result<String, GalatAi> {
    let jenis = provider.jenis_preset.clone().unwrap_or_default();
    let cfg = preset(&jenis);
    if !cfg.terkonfigurasi() {
        return Err(GalatAi::baru(
            cfg.alasan_belum()
                .unwrap_or_else(|| "Preset OAuth belum dikonfigurasi".into()),
        ));
    }
    let state = laravel::str::random(32);
    let verifier = laravel::str::random(48);
    let redirect = redirect_efektif(&cfg, &jenis);
    let mut url = format!(
        "{}?response_type=code&client_id={}&redirect_uri={}&state={}",
        cfg.authorize_url.as_deref().unwrap_or_default(),
        url_encode(cfg.client_id.as_deref().unwrap_or_default()),
        url_encode(&redirect),
        url_encode(&state),
    );
    if let Some(scopes) = &cfg.scopes {
        url.push_str(&format!("&scope={}", url_encode(scopes)));
    }
    if cfg.pkce {
        let challenge = base64url(&Sha256::digest(verifier.as_bytes()));
        url.push_str(&format!(
            "&code_challenge={}&code_challenge_method=S256",
            url_encode(&challenge)
        ));
    }
    for (k, v) in &cfg.param_tambahan {
        url.push_str(&format!("&{}={}", url_encode(k), url_encode(v)));
    }
    update!(provider {
        oauth_state: Some(state.as_str()),
        oauth_verifier: Some(verifier.as_str()),
    })
    .await
    .map_err(|_| GalatAi::baru("Status OAuth tidak bisa disimpan"))?;
    Ok(url)
}

struct BalasanToken {
    access: String,
    refresh: Option<String>,
    expires_in: Option<i64>,
    id_token: Option<String>,
}

/// Detail galat dari badan respons token endpoint: bentuk OAuth2 datar
/// (`{"error": "invalid_grant", "error_description": "..."}`) atau
/// bersarang ala Anthropic (`{"error": {"type": ..., "message": ...}}`).
fn detail_galat_token(body: &serde_json::Value) -> Option<String> {
    let err = &body["error"];
    if let Some(s) = err.as_str() {
        let desk = body["error_description"].as_str();
        return Some(match desk {
            Some(d) => format!("{s}: {d}"),
            None => s.to_owned(),
        });
    }
    if err.is_object() {
        let tipe = err["type"].as_str().unwrap_or("");
        let pesan = err["message"].as_str().unwrap_or("");
        let gabung = format!("{tipe}: {pesan}").trim().trim_matches(':').trim().to_owned();
        if !gabung.is_empty() {
            return Some(gabung);
        }
    }
    None
}

/// Apakah galat refresh menandai refresh token MATI (invalid_grant)?
/// Akun dalam keadaan ini terdegradasi: berhenti mencoba, serahkan ke
/// fallback lintas provider.
pub fn galat_invalid_grant(e: &GalatAi) -> bool {
    e.pesan.contains("invalid_grant")
}

async fn tukar_token(cfg: &super::PresetOAuth, form: serde_json::Value) -> Result<BalasanToken, GalatAi> {
    let token_url = cfg
        .token_url
        .clone()
        .ok_or_else(|| GalatAi::baru("Preset OAuth belum dikonfigurasi — menunggu pemilik"))?;
    let minta = client::post(token_url).accept_json().timeout(20.seconds());
    // Anthropic meminta body JSON; vendor lain form-urlencoded (standar OAuth2).
    let response = if cfg.token_json {
        minta.json(form).await
    } else {
        minta.form(form).await
    }
    .map_err(|_| GalatAi::baru("Server OAuth preset tidak bisa dihubungi"))?;
    let status = response.status().as_u16();
    let body: serde_json::Value = response.json().unwrap_or(serde_json::Value::Null);
    if !(200..300).contains(&status) {
        // Sertakan kode galat vendor (mis. `invalid_grant`) agar pemanggil
        // bisa membedakan akun mati (degraded → fallback lintas provider)
        // dari kegagalan sesaat. Kode galat BUKAN rahasia.
        let detail = detail_galat_token(&body);
        return Err(GalatAi::baru(match detail {
            Some(d) => format!("Server OAuth preset membalas status {status} ({d})"),
            None => format!("Server OAuth preset membalas status {status}"),
        }));
    }
    let access = body["access_token"]
        .as_str()
        .ok_or_else(|| GalatAi::baru("Balasan token OAuth tidak memuat access_token"))?
        .to_owned();
    Ok(BalasanToken {
        access,
        refresh: body["refresh_token"].as_str().map(str::to_owned),
        expires_in: body["expires_in"].as_i64(),
        id_token: body["id_token"].as_str().map(str::to_owned),
    })
}

async fn simpan_token(provider: &mut ProviderAi, t: BalasanToken) -> Result<(), GalatAi> {
    let kedaluwarsa = t
        .expires_in
        .map(|d| dari_epoch(laravel::now().timestamp().as_second() + d));
    let refresh = t.refresh;
    let refresh_ref = refresh.as_deref();
    // id_token lama dipertahankan bila balasan refresh tidak mengirim baru.
    let id_token = t
        .id_token
        .or_else(|| provider.oauth_id_token.as_ref().map(|v| v.as_str().to_owned()));
    let id_ref = id_token.as_deref();
    update!(provider {
        oauth_access: Some(t.access.as_str()),
        oauth_refresh: refresh_ref,
        oauth_id_token: id_ref,
        oauth_kedaluwarsa_pada: kedaluwarsa,
        oauth_state: None::<String>,
        oauth_verifier: None::<&str>,
        status_koneksi: "terhubung",
    })
    .await
    .map_err(|_| GalatAi::baru("Token OAuth tidak bisa disimpan"))?;
    Ok(())
}

/// Inti penukaran kode → token (dipakai callback server + kode manual).
async fn tukar_kode(
    provider: &mut ProviderAi,
    cfg: &super::PresetOAuth,
    kode: &str,
    state_untuk_token: Option<&str>,
) -> Result<(), GalatAi> {
    let jenis = provider.jenis_preset.clone().unwrap_or_default();
    let verifier: String = provider.oauth_verifier.as_deref().cloned().unwrap_or_default();
    let mut form = serde_json::json!({
        "grant_type": "authorization_code",
        "code": kode,
        "redirect_uri": redirect_efektif(cfg, &jenis),
        "client_id": cfg.client_id.clone().unwrap_or_default(),
    });
    if cfg.pkce && !verifier.is_empty() {
        form["code_verifier"] = serde_json::Value::String(verifier);
    }
    if let Some(secret) = &cfg.client_secret {
        form["client_secret"] = serde_json::Value::String(secret.clone());
    }
    // Anthropic mewajibkan `state` ikut pada penukaran varian manual.
    if let Some(s) = state_untuk_token {
        form["state"] = serde_json::Value::String(s.to_owned());
    }
    let token = tukar_token(cfg, form).await?;
    simpan_token(provider, token).await
}

/// Selesaikan callback server: state wajib cocok, lalu tukar kode.
pub async fn selesaikan_callback(provider: &mut ProviderAi, kode: &str, state: &str) -> Result<(), GalatAi> {
    if provider.oauth_state.as_deref() != Some(state) {
        return Err(GalatAi::baru("State OAuth tidak cocok"));
    }
    let jenis = provider.jenis_preset.clone().unwrap_or_default();
    let cfg = preset(&jenis);
    if !cfg.terkonfigurasi() {
        return Err(GalatAi::baru(
            cfg.alasan_belum()
                .unwrap_or_else(|| "Preset OAuth belum dikonfigurasi".into()),
        ));
    }
    tukar_kode(provider, &cfg, kode, None).await
}

/// Uraikan tempelan pemilik menjadi (kode, state?):
/// - URL callback penuh (`http://localhost:1455/auth/callback?code=..&state=..`)
/// - format Anthropic `kode#state` dari halaman tampil-kode
/// - kode polos
pub fn uraikan_kode(masukan: &str) -> (String, Option<String>) {
    let s = masukan.trim();
    if let Some(pos) = s.find('?') {
        let mut kode = String::new();
        let mut state = None;
        for pasang in s[pos + 1..].split('&') {
            let (k, v) = pasang.split_once('=').unwrap_or((pasang, ""));
            match k {
                "code" => kode = url_decode(v),
                "state" => state = Some(url_decode(v)),
                _ => {}
            }
        }
        return (kode, state);
    }
    if let Some((kode, state)) = s.split_once('#') {
        return (kode.trim().to_owned(), Some(state.trim().to_owned()));
    }
    (s.to_owned(), None)
}

/// Selesaikan penukaran KODE MANUAL: pemilik menempel kode (bukan token)
/// dari halaman persetujuan vendor. State — bila ikut terbawa tempelan —
/// wajib cocok dengan state tersimpan; kode terikat PKCE verifier
/// tersimpan, jadi tempelan tanpa state tetap aman.
pub async fn selesaikan_kode_manual(provider: &mut ProviderAi, masukan: &str) -> Result<(), GalatAi> {
    let jenis = provider.jenis_preset.clone().unwrap_or_default();
    let cfg = preset(&jenis);
    if !cfg.terkonfigurasi() {
        return Err(GalatAi::baru(
            cfg.alasan_belum()
                .unwrap_or_else(|| "Preset OAuth belum dikonfigurasi".into()),
        ));
    }
    if provider.oauth_state.is_none() || provider.oauth_verifier.is_none() {
        return Err(GalatAi::baru(
            "Belum ada sesi hubungkan yang aktif — klik Hubungkan dulu, selesaikan persetujuan di vendor, lalu tempel kodenya",
        ));
    }
    let (kode, state) = uraikan_kode(masukan);
    if kode.is_empty() {
        return Err(GalatAi::baru("Kode otorisasi kosong — tempel kode dari halaman vendor"));
    }
    if let Some(s) = &state
        && provider.oauth_state.as_deref() != Some(s.as_str())
    {
        return Err(GalatAi::baru("State OAuth tidak cocok — ulangi dari klik Hubungkan"));
    }
    let state_token = if jenis == "claude" {
        Some(
            state
                .clone()
                .unwrap_or_else(|| provider.oauth_state.clone().unwrap_or_default()),
        )
    } else {
        None
    };
    tukar_kode(provider, &cfg, &kode, state_token.as_deref()).await
}

/// Putuskan koneksi OAuth: hapus token + status kembali `belum`.
pub async fn putuskan(provider: &mut ProviderAi) -> Result<(), GalatAi> {
    update!(provider {
        oauth_access: None::<&str>,
        oauth_refresh: None::<&str>,
        oauth_id_token: None::<&str>,
        akun_email: None::<&str>,
        akun_nama: None::<&str>,
        oauth_kedaluwarsa_pada: None::<laravel::time::Timestamp>,
        oauth_state: None::<String>,
        oauth_verifier: None::<&str>,
        status_koneksi: "belum",
    })
    .await
    .map_err(|_| GalatAi::baru("Koneksi OAuth tidak bisa diputuskan"))?;
    Ok(())
}

fn form_refresh(cfg: &super::PresetOAuth, refresh: &str) -> serde_json::Value {
    let mut form = serde_json::json!({
        "grant_type": "refresh_token",
        "refresh_token": refresh,
        "client_id": cfg.client_id.clone().unwrap_or_default(),
    });
    if let Some(secret) = &cfg.client_secret {
        form["client_secret"] = serde_json::Value::String(secret.clone());
    }
    form
}

/// Gembok refresh per provider (single-flight): refresh token vendor
/// BEROTASI, jadi dua panggilan paralel yang sama-sama menyegarkan bisa
/// saling membatalkan (yang kalah memegang token yang sudah mati).
/// Satu panggilan menyegarkan; yang lain menunggu lalu membaca hasil
/// refresh dari DB.
fn gembok_refresh(provider_id: u64) -> std::sync::Arc<tokio::sync::Mutex<()>> {
    static SEMUA: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashMap<u64, std::sync::Arc<tokio::sync::Mutex<()>>>>,
    > = std::sync::OnceLock::new();
    let peta = SEMUA.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()));
    let mut peta = peta.lock().unwrap_or_else(|e| e.into_inner());
    peta.entry(provider_id)
        .or_insert_with(|| std::sync::Arc::new(tokio::sync::Mutex::new(())))
        .clone()
}

/// Refresh PAKSA atas permintaan pemilik (tombol Refresh, F-OAUTH-2):
/// menukar refresh token sekarang juga, apa pun sisa umur access token.
/// Sukses → token + kedaluwarsa + status `terhubung` diperbarui.
/// Gagal → status `gagal` dan galat berisi alasan vendor.
pub async fn refresh_paksa(provider: &mut ProviderAi) -> Result<(), GalatAi> {
    refresh_paksa_token(provider).await.map(|_| ())
}

/// Seperti [`refresh_paksa`] tetapi mengembalikan access token baru —
/// dipakai jalur chat Anthropic untuk satu retry setelah 401.
pub async fn refresh_paksa_token(provider: &mut ProviderAi) -> Result<String, GalatAi> {
    let gembok = gembok_refresh(provider.id);
    let _jaga = gembok.lock().await;
    // Panggilan paralel lain mungkin baru saja menyegarkan: sinkronkan
    // salinan lokal dari DB sebelum memutuskan menukar lagi.
    if let Ok(Some(segar)) = ProviderAi::find(provider.id).await {
        *provider = segar;
    }
    let refresh: String = provider.oauth_refresh.as_deref().cloned().unwrap_or_default();
    if refresh.is_empty() {
        super::tandai_status(provider.id, "gagal").await;
        return Err(GalatAi::baru(
            "Tidak ada refresh token tersimpan — hubungkan ulang provider",
        ));
    }
    let jenis = provider.jenis_preset.clone().unwrap_or_default();
    let cfg = preset(&jenis);
    match tukar_token(&cfg, form_refresh(&cfg, &refresh)).await {
        Ok(token) => {
            let akses = token.access.clone();
            let token = BalasanToken {
                refresh: token.refresh.or(Some(refresh)),
                ..token
            };
            simpan_token(provider, token).await?;
            Ok(akses)
        }
        Err(e) => {
            super::tandai_status(provider.id, "gagal").await;
            Err(GalatAi::baru(format!("Refresh token gagal: {}", e.pesan)))
        }
    }
}

fn base64url_decode(s: &str) -> Option<Vec<u8>> {
    let mut tabel = [255u8; 256];
    for (i, c) in b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_"
        .iter()
        .enumerate()
    {
        tabel[*c as usize] = i as u8;
    }
    let mut out = Vec::new();
    let mut buf = 0u32;
    let mut bit = 0u32;
    for c in s.bytes() {
        if c == b'=' {
            break;
        }
        let v = tabel[c as usize];
        if v == 255 {
            return None;
        }
        buf = (buf << 6) | v as u32;
        bit += 6;
        if bit >= 8 {
            bit -= 8;
            out.push((buf >> bit) as u8);
        }
    }
    Some(out)
}

/// Klaim JSON dari JWT (id_token / access token) — TANPA verifikasi tanda
/// tangan: token ini diterima langsung dari token endpoint vendor lewat
/// TLS pada penukaran kode/refresh, jadi klaimnya hanya dibaca sebagai
/// identitas tampilan, bukan bukti otentikasi baru.
pub fn klaim_jwt(token: &str) -> Option<serde_json::Value> {
    let payload = token.split('.').nth(1)?;
    let mentah = base64url_decode(payload)?;
    serde_json::from_slice(&mentah).ok()
}

/// Identitas akun hasil cek (F-OAUTH-2).
#[derive(Debug, Default)]
pub struct InfoAkun {
    pub email: Option<String>,
    pub nama: Option<String>,
    /// Sumber identitas: "profil" (endpoint vendor) atau "id_token".
    pub sumber: &'static str,
}

fn ambil_str(v: &serde_json::Value, kunci: &[&str]) -> Option<String> {
    kunci
        .iter()
        .find_map(|k| v[k].as_str().map(str::to_owned).filter(|s| !s.is_empty()))
}

/// Cek akun terhubung (F-OAUTH-2): segarkan token dulu bila perlu, lalu
/// ambil identitas dari vendor — endpoint profil/userinfo bila preset
/// punya, selain itu klaim id_token (ChatGPT). Hasil dipersistensikan
/// handler (akun_email/akun_nama/terakhir_cek_pada). Kegagalan di sini
/// TIDAK mengubah status; handler yang menandai `gagal` agar alasannya
/// tercatat di jejak.
pub async fn cek_akun(provider: &mut ProviderAi) -> Result<InfoAkun, GalatAi> {
    let token = access_token_segresh(provider).await?;
    let jenis = provider.jenis_preset.clone().unwrap_or_default();
    let cfg = preset(&jenis);
    if let Some(url) = cfg.profil_url.clone() {
        let response = client::get(url)
            .token(&token)
            .accept_json()
            .timeout(20.seconds())
            .await
            .map_err(|_| GalatAi::baru("Endpoint profil vendor tidak bisa dihubungi"))?;
        let status = response.status().as_u16();
        let body: serde_json::Value = response.json().unwrap_or(serde_json::Value::Null);
        if !(200..300).contains(&status) {
            return Err(GalatAi::baru(format!(
                "Endpoint profil vendor membalas status {status}"
            )));
        }
        // Bentuk profil Anthropic bersarang di `account`; OIDC datar.
        let akun = if body["account"].is_object() {
            &body["account"]
        } else {
            &body
        };
        let email = ambil_str(akun, &["email", "email_address"]).or_else(|| ambil_str(&body, &["email"]));
        let nama = ambil_str(akun, &["name", "full_name", "display_name"]).or_else(|| ambil_str(&body, &["name"]));
        return Ok(InfoAkun {
            email,
            nama,
            sumber: "profil",
        });
    }
    // ChatGPT/Codex: identitas dari klaim id_token (disimpan saat
    // penukaran); cadangan: klaim access token (juga JWT).
    let klaim = provider
        .oauth_id_token
        .as_ref()
        .and_then(|t| klaim_jwt(t.as_str()))
        .or_else(|| klaim_jwt(&token));
    let Some(klaim) = klaim else {
        return Err(GalatAi::baru(
            "Token balasan vendor tidak memuat id_token — identitas akun tidak tersedia",
        ));
    };
    Ok(InfoAkun {
        email: ambil_str(&klaim, &["email"]),
        nama: ambil_str(&klaim, &["name"]),
        sumber: "id_token",
    })
}

/// Segarkan access token bila kedaluwarsa / <60 detik lagi. Kegagalan
/// refresh menandai provider `gagal` dan membatalkan panggilan (tanpa
/// fallback diam-diam). Mengembalikan access token yang siap pakai.
pub async fn access_token_segresh(provider: &mut ProviderAi) -> Result<String, GalatAi> {
    access_token_segresh_ambang(provider, 60).await
}

/// Seperti [`access_token_segresh`] dengan ambang pra-penerbangan
/// khusus. Jalur chat memakai 120 detik (anjuran audit Claude): token
/// yang hampir mati disegarkan SEBELUM panggilan, bukan gagal di
/// tengah. Refresh berjalan single-flight per provider dan salinan
/// lokal disinkronkan dari DB di dalam gembok (panggilan paralel yang
/// menunggu mendapat token hasil refresh, bukan menukar ulang).
pub async fn access_token_segresh_ambang(provider: &mut ProviderAi, ambang_detik: i64) -> Result<String, GalatAi> {
    let sekarang = laravel::now().timestamp().as_second();
    let kedaluwarsa = provider.oauth_kedaluwarsa_pada.map(|t| t.as_second());
    let perlu_refresh = kedaluwarsa.map(|k| k - sekarang < ambang_detik).unwrap_or(true);
    let access: String = provider.oauth_access.as_deref().cloned().unwrap_or_default();
    if !perlu_refresh && !access.is_empty() {
        return Ok(access);
    }
    let gembok = gembok_refresh(provider.id);
    let _jaga = gembok.lock().await;
    if let Ok(Some(segar)) = ProviderAi::find(provider.id).await {
        *provider = segar;
        let sekarang = laravel::now().timestamp().as_second();
        let kedaluwarsa = provider.oauth_kedaluwarsa_pada.map(|t| t.as_second());
        let access: String = provider.oauth_access.as_deref().cloned().unwrap_or_default();
        if kedaluwarsa.map(|k| k - sekarang >= ambang_detik).unwrap_or(false) && !access.is_empty() {
            return Ok(access);
        }
    }
    let refresh: String = provider.oauth_refresh.as_deref().cloned().unwrap_or_default();
    if refresh.is_empty() {
        super::tandai_status(provider.id, "kedaluwarsa").await;
        return Err(GalatAi::baru(
            "Token OAuth kedaluwarsa dan tidak ada refresh token — hubungkan ulang provider",
        ));
    }
    let jenis = provider.jenis_preset.clone().unwrap_or_default();
    let cfg = preset(&jenis);
    let form = form_refresh(&cfg, &refresh);
    match tukar_token(&cfg, form).await {
        Ok(token) => {
            let access_baru = token.access.clone();
            // Refresh token lama dipertahankan bila server tidak mengirim baru.
            let token = BalasanToken {
                refresh: token.refresh.or(Some(refresh)),
                ..token
            };
            simpan_token(provider, token).await?;
            Ok(access_baru)
        }
        Err(e) => {
            super::tandai_status(provider.id, "gagal").await;
            Err(GalatAi::baru(format!(
                "Refresh token OAuth gagal (status koneksi: gagal): {}",
                e.pesan
            )))
        }
    }
}
