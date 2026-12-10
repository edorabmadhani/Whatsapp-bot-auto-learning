use laravel::auth::Auth;
use laravel::model::{create, update};
use laravel::prelude::*;
use serde_json::json;
use std::collections::HashMap;

use crate::gateway::{GalatGateway, KlienGateway};
use crate::http::balasan;
use crate::http::daftar::{ParamDaftar, bungkus};
use crate::http::tenant::{Akses, PeranTenant};
use crate::models::{KoneksiKirim, ModeJalur, Nomor, Pengaturan, Percakapan, Usaha, User, nomor_valid};
use crate::{akses_login, saring_tenant};

async fn ringkasan(n: &Nomor, usaha_nama: &HashMap<u64, String>) -> serde_json::Value {
    // Panel perlu tahu ini SEBELUM dialog Hapus: nomor berriwayat hanya
    // ditandai terputus (riwayat dipertahankan), bukan hilang permanen.
    let punya_percakapan = Percakapan::query()
        .filter(Percakapan::nomor_id.eq(n.id))
        .count()
        .await
        .unwrap_or(0)
        > 0;
    // Tempelan multi-usaha dari pivot: daftar lengkap + penanda utama.
    // `usaha_id`/`usaha_nama` tetap dikirim (usaha utama) demi kompat.
    let tempelan = n.daftar_usaha().await.unwrap_or_default();
    let daftar_usaha: Vec<serde_json::Value> = tempelan
        .iter()
        .map(|t| {
            json!({
                "id": t.usaha_id,
                "nama": usaha_nama.get(&t.usaha_id).cloned(),
                "utama": t.utama,
            })
        })
        .collect();
    json!({
        "id": n.id,
        "nomor": n.nomor,
        "jalur": n.jalur,
        "usaha_id": n.usaha_id,
        "usaha_nama": n.usaha_id.and_then(|id| usaha_nama.get(&id).cloned()),
        "usaha": daftar_usaha,
        "koneksi_kirim_id": n.koneksi_kirim_id,
        "label": n.label,
        "dipakai_sistem_lama": n.dipakai_sistem_lama,
        "auto_reply": n.auto_reply,
        "aktif": n.aktif,
        "status": n.status,
        "status_koneksi": n.status,
        "punya_percakapan": punya_percakapan,
    })
}

pub async fn peta_usaha() -> HashMap<u64, String> {
    Usaha::query()
        .get()
        .await
        .map(|semua| semua.into_iter().map(|u| (u.id, u.nama)).collect())
        .unwrap_or_default()
}

/// Selaraskan nomor official dari koneksi Kirim yang boleh dilihat
/// pemanggil (`None` = semua; termasuk koneksi lama Rencana 1).
pub async fn selaraskan(lingkup: Option<&[u64]>) {
    if let Ok(semua) = KoneksiKirim::query().get().await {
        for k in &semua {
            let boleh = match (lingkup, k.usaha_id) {
                (None, _) => true,
                (Some(ids), Some(u)) => ids.contains(&u),
                (Some(_), None) => false,
            };
            if boleh {
                let _ = Nomor::sinkron_koneksi(k).await;
            }
        }
    }
}

pub async fn index(auth: Auth<User>, Query(param): Query<ParamDaftar>) -> Response {
    let akses = akses_login!(auth);
    selaraskan(akses.ids(PeranTenant::Staf).as_deref()).await;
    let mut q = saring_tenant!(Nomor::query(), Nomor::usaha_id, &akses);
    if let Some(c) = param.cari.as_deref().filter(|s| !s.trim().is_empty()) {
        q = q.filter(Nomor::nomor.contains(c.to_owned()));
    }
    let total = match q.count().await {
        Ok(t) => t,
        Err(_) => return balasan::galat(500, "Nomor tidak bisa dibaca"),
    };
    match q
        .order_by(Nomor::id.asc())
        .limit(param.per_halaman())
        .offset(param.offset())
        .get()
        .await
    {
        Ok(semua) => {
            let peta = peta_usaha().await;
            let mut items = Vec::new();
            for n in &semua {
                items.push(ringkasan(n, &peta).await);
            }
            bungkus(items, total, &param).into_response()
        }
        Err(_) => balasan::galat(500, "Nomor tidak bisa dibaca"),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct UbahNomor {
    pub usaha_id: Option<u64>,
    /// Tempelan multi-usaha: himpunan lengkap menggantikan yang lama
    /// (array kosong = lepas semua tempelan). Bila diisi, `usaha_id`
    /// lama diabaikan.
    pub usaha_ids: Option<Vec<u64>>,
    /// Usaha utama di dalam `usaha_ids` (wajib anggota himpunan).
    pub usaha_utama_id: Option<u64>,
    pub label: Option<String>,
    pub dipakai_sistem_lama: Option<bool>,
    pub auto_reply: Option<bool>,
    pub aktif: Option<bool>,
}

pub async fn update(auth: Auth<User>, Params(id): Params<u64>, Valid(input): Valid<UbahNomor>) -> Response {
    let akses = akses_login!(auth);
    let mut n = match Nomor::find(id).await {
        Ok(Some(n)) if akses.boleh_opt(n.usaha_id, PeranTenant::Admin) => n,
        Ok(_) => return balasan::galat(404, "Nomor tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Nomor tidak bisa dibaca"),
    };
    // Tempelan usaha: bentuk multi (`usaha_ids`) didahulukan; bentuk
    // tunggal lama (`usaha_id`) diperlakukan sebagai himpunan satu
    // anggota yang sekaligus utama — keduanya lewat `tetapkan_usaha`
    // agar pivot + cermin selalu konsisten.
    let tempelan: Option<(Vec<u64>, Option<u64>)> = if let Some(ids) = &input.usaha_ids {
        Some((ids.clone(), input.usaha_utama_id))
    } else {
        input.usaha_id.map(|id| (vec![id], Some(id)))
    };
    if let Some((ids, utama)) = tempelan {
        for uid in &ids {
            // Hanya usaha milik pemanggil; usaha tenant lain = 404.
            if let Err(r) = akses.wajib(*uid, PeranTenant::Admin) {
                return r;
            }
            match Usaha::find(*uid).await {
                Ok(Some(_)) => {}
                Ok(None) => return balasan::galat(422, "Usaha tidak ditemukan"),
                Err(_) => return balasan::galat(500, "Usaha tidak bisa dibaca"),
            }
        }
        if ids.is_empty() && !akses.platform {
            return balasan::galat(422, "Nomor harus tetap terhubung ke minimal satu usaha");
        }
        if let Some(u) = utama {
            if !ids.contains(&u) {
                return balasan::galat(422, "Usaha utama harus termasuk usaha yang ditempel");
            }
        }
        if n.tetapkan_usaha(&ids, utama).await.is_err() {
            return balasan::galat(500, "Nomor tidak bisa disimpan");
        }
    }
    if let Some(label) = &input.label {
        let nilai = if label.trim().is_empty() {
            None
        } else {
            Some(label.trim().to_owned())
        };
        if update!(n { label: nilai }).await.is_err() {
            return balasan::galat(500, "Nomor tidak bisa disimpan");
        }
    }
    if let Some(v) = input.dipakai_sistem_lama {
        if update!(n { dipakai_sistem_lama: v }).await.is_err() {
            return balasan::galat(500, "Nomor tidak bisa disimpan");
        }
    }
    if let Some(v) = input.aktif {
        // Sakelar utama: bebas dari auto_reply & sistem lama — guard
        // pipeline yang memutuskan urutan penolakannya.
        if update!(n { aktif: v }).await.is_err() {
            return balasan::galat(500, "Nomor tidak bisa disimpan");
        }
    }
    if let Some(v) = input.auto_reply {
        // Anti-goal PRD §6: nomor yang masih dipakai sistem lama tidak boleh auto-reply di ULTIWA.
        if v && n.dipakai_sistem_lama {
            return balasan::galat(
                422,
                "Nomor masih dipakai sistem lama — auto-reply tidak boleh dinyalakan",
            );
        }
        if update!(n { auto_reply: v }).await.is_err() {
            return balasan::galat(500, "Nomor tidak bisa disimpan");
        }
    }
    let peta = peta_usaha().await;
    balasan::ok(ringkasan(&n, &peta).await).into_response()
}

// ---------- Nomor unofficial (gateway Baileys, Rencana 3) ----------

// Catatan (keputusan pemilik 2026-12-05): satu nomor BOLEH dipakai dua
// gateway sekaligus sebagai linked device terpisah (maks 4 companion,
// kredensial sendiri-sendiri) — tidak ada blokir nomor tertentu di sini.
// Nomor yang sama juga boleh TERDAFTAR di dua jalur sekaligus (baris
// official Kirim + baris unofficial di sini); semua lookup nomor di jalur
// penautan bersifat per-jalur lewat `Nomor::cari`.
// Pengamannya: nomor yang baru ditautkan mulai aktif=false (record-only,
// tanpa auto-reply) sampai pemilik menyalakan sakelarnya sendiri.

fn galat_gateway(e: GalatGateway) -> Response {
    match e {
        GalatGateway::TakTerjangkau => balasan::galat(502, "Gateway tidak bisa dihubungi"),
        GalatGateway::Ditolak(p) => balasan::galat(422, &p),
        GalatGateway::Lain(p) => balasan::galat(502, &p),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct MulaiUnofficial {
    pub nomor: String,
    /// Usaha pemilik nomor. Wajib untuk tenant (kecuali hanya punya satu
    /// usaha); superadmin platform boleh mengosongkan (nomor milik platform).
    pub usaha_id: Option<u64>,
    /// Persetujuan eksplisit risiko ban jalur unofficial (wajib untuk tenant).
    pub setuju_risiko_unofficial: Option<bool>,
}

/// Usaha tujuan nomor baru dari input + hak pemanggil.
fn usaha_tujuan(akses: &Akses, usaha_id: Option<u64>) -> Result<Option<u64>, Response> {
    match usaha_id {
        Some(id) => {
            akses.wajib(id, PeranTenant::Admin)?;
            Ok(Some(id))
        }
        None if akses.platform => Ok(None),
        None => match akses.ids(PeranTenant::Admin).as_deref() {
            Some([satu]) => Ok(Some(*satu)),
            _ => Err(balasan::galat(422, "usaha_id wajib diisi")),
        },
    }
}

pub async fn mulai_unofficial(auth: Auth<User>, Valid(input): Valid<MulaiUnofficial>) -> Response {
    let akses = akses_login!(auth);
    let usaha_tujuan = match usaha_tujuan(&akses, input.usaha_id) {
        Ok(u) => u,
        Err(r) => return r,
    };
    if !akses.platform && input.setuju_risiko_unofficial != Some(true) {
        return balasan::galat(
            422,
            "Jalur unofficial berisiko nomor WhatsApp diblokir. Setujui risiko (setuju_risiko_unofficial: true) untuk melanjutkan",
        );
    }
    let nomor: String = input.nomor.chars().filter(|c| c.is_ascii_digit()).collect();
    if !nomor_valid(&nomor) {
        return balasan::galat(422, "Format nomor tidak valid (awali 62, 8–13 digit setelahnya)");
    }
    match Pengaturan::ambil().await {
        Ok(s) if s.mode_jalur == ModeJalur::Cloud => {
            return balasan::galat(422, "Mode jalur Cloud API saja — gateway Baileys tidak aktif");
        }
        Ok(_) => {}
        Err(_) => return balasan::galat(500, "Pengaturan tidak bisa dibaca"),
    }

    // Lookup per-jalur: baris official untuk nomor yang sama TIDAK
    // menghalangi penautan unofficial (registrasi ganda diizinkan pemilik
    // 2026-12-05); hanya duplikat di jalur unofficial yang ditolak.
    let ada = match Nomor::cari(&nomor, "unofficial").await {
        Ok(a) => a,
        Err(_) => return balasan::galat(500, "Nomor tidak bisa dibaca"),
    };
    let mut n = match ada {
        Some(n) => {
            // Satu nomor pada satu jalur tidak boleh diklaim dua tenant:
            // baris milik tenant lain / platform ditolak tanpa membocorkan pemiliknya.
            let milik_sendiri = match n.usaha_id {
                Some(_) => akses.boleh_opt(n.usaha_id, PeranTenant::Admin),
                None => akses.platform,
            };
            if !milik_sendiri {
                return balasan::galat(422, "Nomor tidak dapat dipakai (sudah terdaftar)");
            }
            if n.status == "connected" || n.status == "terhubung" {
                return balasan::galat(422, "Nomor sudah terhubung");
            }
            n
        }
        None => {
            if let Some(uid) = usaha_tujuan {
                if let Err(d) = crate::kuota::cek_nomor(uid).await {
                    return balasan::galat(402, &d.0);
                }
            }
            match create!(Nomor {
                nomor: nomor.as_str(),
                jalur: "unofficial",
                status: "belum-terhubung",
                dibuat_pada: laravel::now(),
            })
            .await
            {
                Ok(mut n) => {
                    if let Some(uid) = usaha_tujuan {
                        if n.tetapkan_usaha(&[uid], Some(uid)).await.is_err() {
                            return balasan::galat(500, "Nomor tidak bisa disimpan");
                        }
                    }
                    n
                }
                Err(_) => return balasan::galat(500, "Nomor tidak bisa disimpan"),
            }
        }
    };
    if let Some(uid) = usaha_tujuan {
        if !akses.platform {
            if let Ok(Some(mut u)) = Usaha::find(uid).await {
                if u.risiko_unofficial_disetujui_pada.is_none() {
                    let _ = update!(u { risiko_unofficial_disetujui_pada: Some(laravel::now()) }).await;
                }
            }
        }
    }
    crate::audit::catat(&akses, "nomor.unofficial_mulai", n.usaha_id, Some(("nomor", n.id)), None).await;

    match KlienGateway::baru().mulai(&nomor, false).await {
        Ok(s) => {
            if !s.status.is_empty() {
                let st = s.status.clone();
                let _ = update!(n {
                    status: st.as_str(),
                    status_pada: Some(laravel::now())
                })
                .await;
            }
            balasan::ok(json!({
                "nomor": nomor,
                "status": if s.status.is_empty() { n.status.clone() } else { s.status },
                "qr": s.qr,
                "pairing_code": s.pairing_code,
            }))
            .into_response()
        }
        Err(e) => galat_gateway(e),
    }
}

async fn cari_unofficial(auth: &Auth<User>, nomor: &str, minimum: PeranTenant) -> Result<Nomor, Response> {
    let akses = crate::http::tenant::akses(auth).await?;
    match Nomor::cari(nomor, "unofficial").await {
        Ok(Some(n)) if akses.boleh_opt(n.usaha_id, minimum) => Ok(n),
        Ok(_) => Err(balasan::galat(404, "Nomor unofficial tidak ditemukan")),
        Err(_) => Err(balasan::galat(500, "Nomor tidak bisa dibaca")),
    }
}

pub async fn status_unofficial(auth: Auth<User>, Params(nomor): Params<String>) -> Response {
    let mut n = match cari_unofficial(&auth, &nomor, PeranTenant::Staf).await {
        Ok(n) => n,
        Err(r) => return r,
    };
    match KlienGateway::baru().status(&nomor).await {
        Ok(Some(s)) => {
            if !s.status.is_empty() && s.status != n.status {
                let st = s.status.clone();
                let _ = update!(n {
                    status: st.as_str(),
                    status_pada: Some(laravel::now())
                })
                .await;
            }
            balasan::ok(json!({
                "nomor": nomor,
                "status": if s.status.is_empty() { n.status.clone() } else { s.status },
                "qr": s.qr,
                "pairing_code": s.pairing_code,
                "status_pada": n.status_pada.map(|t| t.as_second()),
            }))
            .into_response()
        }
        // Gateway tidak mengenal nomor ini / sedang mati: tampilkan status
        // terakhir yang tersimpan di panel.
        Ok(None) | Err(_) => balasan::ok(json!({
            "nomor": nomor,
            "status": n.status,
            "qr": null,
            "pairing_code": null,
            "status_pada": n.status_pada.map(|t| t.as_second()),
        }))
        .into_response(),
    }
}

pub async fn kode_unofficial(auth: Auth<User>, Params(nomor): Params<String>) -> Response {
    if let Err(r) = cari_unofficial(&auth, &nomor, PeranTenant::Admin).await {
        return r;
    }
    match KlienGateway::baru().kode(&nomor).await {
        Ok(kode) => balasan::ok(json!({ "nomor": nomor, "pairing_code": kode })).into_response(),
        Err(e) => galat_gateway(e),
    }
}

/// Kegagalan memanggil gateway saat putus/hapus dicatat sebagai
/// peringatan — sesi yang sudah mati di gateway (mis. needs-manual)
/// tidak boleh memveto hasil lokal.
async fn catat_gagal_gateway(e: &GalatGateway, n: &Nomor, aksi: &str) {
    crate::log_error::catat(
        crate::log_error::PERINGATAN,
        crate::log_error::GATEWAY,
        &format!(
            "Panggilan sesi gateway gagal saat {aksi} nomor {} — hasil lokal tetap dijalankan: {e:?}",
            n.nomor
        ),
        Some(json!({ "nomor": n.nomor, "aksi": aksi })),
        n.usaha_id,
        Some(n.id),
    )
    .await;
}

pub async fn putus_unofficial(auth: Auth<User>, Params(nomor): Params<String>) -> Response {
    let mut n = match cari_unofficial(&auth, &nomor, PeranTenant::Admin).await {
        Ok(n) => n,
        Err(r) => return r,
    };
    // Putuskan SAJA (best-effort): sesi di gateway berhenti, kredensial
    // DIPERTAHANKAN — Sambungkan ulang bisa menyambung lagi tanpa QR
    // selama kredensial masih sah. Baris selalu dipertahankan.
    if let Err(e) = KlienGateway::baru().putus(&nomor).await {
        catat_gagal_gateway(&e, &n, "putus_unofficial").await;
    }
    match update!(n {
        status: "terputus",
        status_pada: Some(laravel::now())
    })
    .await
    {
        Ok(_) => laravel::http::StatusCode::NO_CONTENT.into_response(),
        Err(_) => balasan::galat(500, "Nomor tidak bisa diperbarui"),
    }
}

pub async fn hapus_unofficial(auth: Auth<User>, Params(nomor): Params<String>) -> Response {
    let n = match cari_unofficial(&auth, &nomor, PeranTenant::Admin).await {
        Ok(n) => n,
        Err(r) => return r,
    };
    // Pembersihan sesi di gateway bersifat best-effort: sesi yang sudah
    // mati di gateway (mis. needs-manual) bisa membuat panggilan ini
    // timeout/gagal — itu tidak boleh memveto hasil lokal. Kegagalannya
    // dicatat sebagai peringatan; putusan lokal di bawah tetap berjalan.
    if let Err(e) = KlienGateway::baru().hapus(&nomor).await {
        catat_gagal_gateway(&e, &n, "hapus_unofficial").await;
    }
    // Riwayat percakapan tidak boleh yatim: nomor yang sudah punya percakapan
    // hanya ditandai terputus; baris dihapus hanya bila belum ada percakapan.
    let punya_percakapan = Percakapan::query()
        .filter(Percakapan::nomor_id.eq(n.id))
        .count()
        .await
        .unwrap_or(0)
        > 0;
    if punya_percakapan {
        let mut n = n;
        match update!(n {
            status: "terputus",
            status_pada: Some(laravel::now())
        })
        .await
        {
            Ok(_) => laravel::http::StatusCode::NO_CONTENT.into_response(),
            Err(_) => balasan::galat(500, "Nomor tidak bisa diperbarui"),
        }
    } else {
        match n.delete().await {
            Ok(_) => laravel::http::StatusCode::NO_CONTENT.into_response(),
            Err(_) => balasan::galat(500, "Nomor tidak bisa dihapus"),
        }
    }
}
