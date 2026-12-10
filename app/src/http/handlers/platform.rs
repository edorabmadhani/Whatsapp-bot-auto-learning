//! Panel superadmin platform (Fase 3/7): daftar tenant, aktivasi dan
//! perpanjangan MANUAL (tanpa payment gateway), ganti paket,
//! penangguhan usaha/akun. Semua aksi dicatat di audit log.

use laravel::auth::Auth;
use laravel::model::update;
use laravel::prelude::*;
use serde_json::json;

use crate::akses_login;
use crate::http::balasan;
use crate::http::daftar::{ParamDaftar, bungkus};
use crate::http::tenant::{Akses, adalah_superadmin_platform};
use crate::models::percakapan::dari_epoch;
use crate::models::{AnggotaUsaha, Invoice, Nomor, Paket, PemakaianBulanan, TiketBantuan, Usaha, User};

const STATUS_VALID: [&str; 4] = ["trial", "aktif", "tunggakan", "ditangguhkan"];
const MAKS_HARI: i64 = 3650;

fn sekarang() -> i64 {
    laravel::now().timestamp().as_second()
}

fn platform(akses: &Akses) -> Result<(), Response> {
    akses.wajib_platform()
}

async fn ringkas_tenant(u: &Usaha) -> serde_json::Value {
    let anggota = AnggotaUsaha::query()
        .filter(AnggotaUsaha::usaha_id.eq(u.id) & AnggotaUsaha::peran.eq("owner"))
        .get()
        .await
        .unwrap_or_default();
    let mut owner = Vec::new();
    for a in &anggota {
        if let Ok(Some(user)) = User::find(a.user_id).await {
            owner.push(user.email);
        }
    }
    let mut r = crate::kuota::ringkasan(u).await;
    r["nama"] = json!(u.nama);
    r["slug"] = json!(u.slug);
    r["aktif"] = json!(u.aktif);
    r["owner"] = json!(owner);
    let nomor = Nomor::query()
        .filter(Nomor::usaha_id.eq(u.id))
        .get()
        .await
        .unwrap_or_default();
    r["nomor_terhubung"] = json!(nomor.iter().filter(|n| n.status == "terhubung").count());
    r["nomor_aktif"] = json!(nomor.iter().filter(|n| n.aktif).count());
    r["wa_terverifikasi"] = json!(u.wa_terverifikasi_pada.is_some());
    r
}

/// `GET /api/platform/tenant`
pub async fn index(auth: Auth<User>, Query(param): Query<ParamDaftar>) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = platform(&akses) {
        return r;
    }
    let semua = Usaha::query().order_by(Usaha::id.asc()).get().await.unwrap_or_default();
    let cari = param
        .cari
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase);
    let tersaring: Vec<&Usaha> = semua
        .iter()
        .filter(|u| cari.as_deref().is_none_or(|c| u.nama.to_lowercase().contains(c) || u.slug.contains(c)))
        .collect();
    let total = tersaring.len() as u64;
    let mut items = Vec::new();
    for u in tersaring
        .into_iter()
        .skip(param.offset() as usize)
        .take(param.per_halaman() as usize)
    {
        items.push(ringkas_tenant(u).await);
    }
    bungkus(items, total, &param).into_response()
}

/// `GET /api/platform/pengguna` — semua pengguna terdaftar, termasuk yang
/// belum punya usaha (mis. register saat pendaftaran tertutup, menunggu
/// diizinkan superadmin lewat allowlist).
pub async fn pengguna_index(auth: Auth<User>, Query(param): Query<ParamDaftar>) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = platform(&akses) {
        return r;
    }
    let semua = User::query().order_by(User::id.asc()).get().await.unwrap_or_default();
    let cari = param
        .cari
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase);
    let tersaring: Vec<&User> = semua
        .iter()
        .filter(|u| {
            cari.as_deref()
                .is_none_or(|c| u.name.to_lowercase().contains(c) || u.email.to_lowercase().contains(c))
        })
        .collect();
    let total = tersaring.len() as u64;
    let mut items = Vec::new();
    for u in tersaring
        .into_iter()
        .skip(param.offset() as usize)
        .take(param.per_halaman() as usize)
    {
        let anggota = AnggotaUsaha::query()
            .filter(AnggotaUsaha::user_id.eq(u.id))
            .get()
            .await
            .unwrap_or_default();
        let mut usaha = Vec::new();
        for a in &anggota {
            let nama = Usaha::find(a.usaha_id).await.ok().flatten().map(|x| x.nama);
            usaha.push(json!({
                "usaha_id": a.usaha_id,
                "nama": nama,
                "peran": a.peran,
                "status": a.status,
            }));
        }
        items.push(json!({
            "id": u.id,
            "nama": u.name,
            "email": u.email,
            "status": u.status,
            "superadmin_platform": adalah_superadmin_platform(u),
            "usaha": usaha,
            "terdaftar_pada": u.created_at.as_second(),
        }));
    }
    bungkus(items, total, &param).into_response()
}

#[laravel::query]
pub struct ParamJatuhTempo {
    /// Jendela ke depan dalam hari (default 7, maks 90).
    pub hari: Option<i64>,
}

/// `GET /api/platform/jatuh-tempo?hari=7` — tenant yang trial/langganannya
/// berakhir dalam N hari atau sudah lewat (daftar kerja penagihan/perpanjangan
/// manual; pengingat ke pelanggan dikirim pemilik sendiri, bukan sistem).
pub async fn jatuh_tempo(auth: Auth<User>, Query(param): Query<ParamJatuhTempo>) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = platform(&akses) {
        return r;
    }
    let hari = param.hari.unwrap_or(7).clamp(1, 90);
    let batas = sekarang() + hari * 86_400;
    let semua = Usaha::query().order_by(Usaha::id.asc()).get().await.unwrap_or_default();
    let mut items = Vec::new();
    for u in semua.iter().filter(|u| u.aktif && u.status_tenant != "ditangguhkan") {
        let berakhir = if u.status_tenant == "trial" {
            u.trial_berakhir_pada
        } else {
            u.langganan_berakhir_pada
        }
        .map(|t| t.as_second());
        let Some(berakhir) = berakhir else { continue };
        if berakhir > batas {
            continue;
        }
        let mut r = ringkas_tenant(u).await;
        r["berakhir_pada"] = json!(berakhir);
        r["sisa_hari"] = json!((berakhir - sekarang()).div_euclid(86_400));
        items.push(r);
    }
    items.sort_by_key(|r| r["berakhir_pada"].as_i64().unwrap_or(0));
    balasan::ok(json!({ "hari": hari, "total": items.len(), "items": items })).into_response()
}

/// `GET /api/platform/paket`
pub async fn paket(auth: Auth<User>) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = platform(&akses) {
        return r;
    }
    let semua = Paket::query().order_by(Paket::id.asc()).get().await.unwrap_or_default();
    let items: Vec<_> = semua
        .iter()
        .map(|p| {
            json!({
                "id": p.id, "nama": p.nama, "aktif": p.aktif,
                "limit_nomor": p.limit_nomor, "limit_anggota": p.limit_anggota,
                "limit_ai_per_bulan": p.limit_ai_per_bulan,
                "limit_dokumen": p.limit_dokumen, "limit_grup": p.limit_grup,
                "harga_bulanan": p.harga_bulanan,
            })
        })
        .collect();
    balasan::ok(json!({ "items": items })).into_response()
}

#[laravel::input]
#[validate(anyone)]
pub struct UbahTenant {
    pub status_tenant: Option<String>,
    pub paket_id: Option<u64>,
    /// Perpanjang langganan N hari dari akhir masa aktif (atau dari
    /// sekarang bila sudah lewat); sekaligus mengaktifkan tenant.
    pub perpanjang_langganan_hari: Option<i64>,
    pub perpanjang_trial_hari: Option<i64>,
}

/// `PATCH /api/platform/tenant/{id}` — aktivasi/perpanjangan manual.
pub async fn update(auth: Auth<User>, Params(id): Params<u64>, Valid(input): Valid<UbahTenant>) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = platform(&akses) {
        return r;
    }
    let mut u = match Usaha::find(id).await {
        Ok(Some(u)) => u,
        Ok(None) => return balasan::galat(404, "Usaha tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Usaha tidak bisa dibaca"),
    };
    for hari in [input.perpanjang_langganan_hari, input.perpanjang_trial_hari].into_iter().flatten() {
        if !(1..=MAKS_HARI).contains(&hari) {
            return balasan::galat(422, "Jumlah hari harus 1–3650");
        }
    }
    if let Some(st) = input.status_tenant.as_deref() {
        if !STATUS_VALID.contains(&st) {
            return balasan::galat(422, "status_tenant harus trial, aktif, tunggakan, atau ditangguhkan");
        }
    }
    if let Some(pid) = input.paket_id {
        match Paket::find(pid).await {
            Ok(Some(p)) if p.aktif => {}
            _ => return balasan::galat(422, "Paket tidak ditemukan atau tidak aktif"),
        }
    }
    let sebelum = json!({
        "status_tenant": u.status_tenant, "paket_id": u.paket_id,
        "langganan_berakhir_pada": u.langganan_berakhir_pada.map(|t| t.as_second()),
        "trial_berakhir_pada": u.trial_berakhir_pada.map(|t| t.as_second()),
    });
    let now = sekarang();
    let mut status = input.status_tenant.clone();
    let mut langganan = u.langganan_berakhir_pada;
    let mut trial = u.trial_berakhir_pada;
    if let Some(hari) = input.perpanjang_langganan_hari {
        let dasar = langganan.map(|t| t.as_second()).unwrap_or(0).max(now);
        langganan = Some(dari_epoch(dasar + hari * 86_400));
        if status.is_none() {
            status = Some("aktif".to_owned());
        }
    }
    if let Some(hari) = input.perpanjang_trial_hari {
        let dasar = trial.map(|t| t.as_second()).unwrap_or(0).max(now);
        trial = Some(dari_epoch(dasar + hari * 86_400));
    }
    let status = status.unwrap_or_else(|| u.status_tenant.clone());
    let paket_id = input.paket_id.or(u.paket_id);
    let hasil = update!(u {
        status_tenant: status.as_str(),
        paket_id: paket_id,
        langganan_berakhir_pada: langganan,
        trial_berakhir_pada: trial,
    })
    .await;
    if hasil.is_err() {
        return balasan::galat(500, "Usaha tidak bisa disimpan");
    }
    crate::audit::catat(
        &akses,
        "platform.tenant_ubah",
        Some(id),
        Some(("usaha", id)),
        Some(json!({ "sebelum": sebelum, "input": {
            "status_tenant": input.status_tenant, "paket_id": input.paket_id,
            "perpanjang_langganan_hari": input.perpanjang_langganan_hari,
            "perpanjang_trial_hari": input.perpanjang_trial_hari,
        }})),
    )
    .await;
    balasan::ok(ringkas_tenant(&u).await).into_response()
}

async fn setelan_pendaftaran() -> serde_json::Value {
    use crate::models::Pengaturan;
    let mode = Pengaturan::nilai("pendaftaran").await.ok().flatten();
    let terbuka = mode.as_deref() == Some("terbuka");
    let email: Vec<String> = Pengaturan::nilai("pendaftaran_email")
        .await
        .ok()
        .flatten()
        .unwrap_or_default()
        .split([',', ';', '\n'])
        .map(|e| e.trim().to_owned())
        .filter(|e| !e.is_empty())
        .collect();
    json!({ "mode": if terbuka { "terbuka" } else { "undangan" }, "email_diizinkan": email })
}

/// `GET /api/platform/pendaftaran` — mode pendaftaran + daftar email beta.
pub async fn pendaftaran_show(auth: Auth<User>) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = platform(&akses) {
        return r;
    }
    balasan::ok(setelan_pendaftaran().await).into_response()
}

#[laravel::input]
#[validate(anyone)]
pub struct UbahPendaftaran {
    /// "undangan" (beta tertutup, default) atau "terbuka".
    pub mode: Option<String>,
    /// Mengganti seluruh daftar email yang boleh membuat usaha.
    pub email_diizinkan: Option<Vec<String>>,
}

/// `PUT /api/platform/pendaftaran` — buka/tutup pendaftaran tanpa deploy.
pub async fn pendaftaran_update(auth: Auth<User>, Valid(input): Valid<UbahPendaftaran>) -> Response {
    use crate::models::Pengaturan;
    let akses = akses_login!(auth);
    if let Err(r) = platform(&akses) {
        return r;
    }
    if let Some(mode) = input.mode.as_deref() {
        if mode != "terbuka" && mode != "undangan" {
            return balasan::galat(422, "mode harus undangan atau terbuka");
        }
    }
    let mut daftar: Vec<String> = Vec::new();
    if let Some(email) = input.email_diizinkan.as_ref() {
        if email.len() > 500 {
            return balasan::galat(422, "Maksimal 500 email");
        }
        for e in email {
            let e = e.trim().to_lowercase();
            if e.is_empty() {
                continue;
            }
            if e.len() > 190 || !e.contains('@') || e.contains([',', ';', '\n', ' ']) {
                return balasan::galat(422, "Format email tidak valid");
            }
            if !daftar.contains(&e) {
                daftar.push(e);
            }
        }
    }
    if let Some(mode) = input.mode.as_deref() {
        if Pengaturan::simpan("pendaftaran", mode).await.is_err() {
            return balasan::galat(500, "Pengaturan tidak bisa disimpan");
        }
    }
    if input.email_diizinkan.is_some() && Pengaturan::simpan("pendaftaran_email", &daftar.join(",")).await.is_err() {
        return balasan::galat(500, "Pengaturan tidak bisa disimpan");
    }
    // Beri tahu user yang baru di-approve (allowlist) tanpa login ulang:
    // notifikasi panel + polling status pendaftaran.
    if let Some(email) = input.email_diizinkan.as_ref() {
        for e in email {
            if let Ok(Some(u)) = User::first_where(User::email.eq(e.trim().to_lowercase().as_str())).await {
                crate::notifikasi::untuk_user(
                    u.id,
                    "pendaftaran_diizinkan",
                    "Anda sudah diizinkan membuat usaha",
                    "Admin ULTIWA menyetujui akun Anda. Silakan lanjut membuat usaha dari panel.",
                    Some(format!("diizinkan:{}", u.id)),
                )
                .await;
            }
        }
    }
    crate::audit::catat(
        &akses,
        "platform.pendaftaran_ubah",
        None,
        None,
        Some(json!({ "mode": input.mode, "jumlah_email": input.email_diizinkan.as_ref().map(|d| d.len()) })),
    )
    .await;
    balasan::ok(setelan_pendaftaran().await).into_response()
}

#[laravel::input]
#[validate(anyone)]
pub struct Tangguhkan {
    #[validate(required)]
    pub tangguhkan: bool,
}

/// `POST /api/platform/pengguna/{id}/tangguhkan` — anti-penyalahgunaan.
pub async fn tangguhkan_pengguna(
    auth: Auth<User>,
    Params(id): Params<u64>,
    Valid(input): Valid<Tangguhkan>,
) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = platform(&akses) {
        return r;
    }
    let mut target = match User::find(id).await {
        Ok(Some(u)) => u,
        Ok(None) => return balasan::galat(404, "Pengguna tidak ditemukan"),
        Err(_) => return balasan::galat(500, "Pengguna tidak bisa dibaca"),
    };
    if adalah_superadmin_platform(&target) {
        return balasan::galat(422, "Superadmin platform tidak bisa ditangguhkan");
    }
    let status = if input.tangguhkan { "ditangguhkan" } else { "aktif" };
    if update!(target { status: status }).await.is_err() {
        return balasan::galat(500, "Status pengguna tidak bisa disimpan");
    }
    crate::audit::catat(
        &akses,
        if input.tangguhkan { "platform.pengguna_tangguhkan" } else { "platform.pengguna_aktifkan" },
        None,
        Some(("user", id)),
        None,
    )
    .await;
    balasan::ok(json!({ "id": id, "status": status })).into_response()
}


/// `GET /api/platform/ringkasan` — KPI satu layar untuk superadmin:
/// pengguna, tenant, keuangan manual, operasional, sistem. Semua angka
/// dari data nyata; harga yang belum diatur dilaporkan apa adanya
/// (MRR hanya dari tenant aktif yang harganya diketahui).
pub async fn ringkasan(auth: Auth<User>) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = platform(&akses) {
        return r;
    }
    let now = sekarang();
    let users = User::query().get().await.unwrap_or_default();
    let anggota = AnggotaUsaha::query().get().await.unwrap_or_default();
    let usaha = Usaha::query().get().await.unwrap_or_default();
    let paket = Paket::query().get().await.unwrap_or_default();
    let invoice = Invoice::query().get().await.unwrap_or_default();
    let tiket = TiketBantuan::query().get().await.unwrap_or_default();
    let nomor = Nomor::query().get().await.unwrap_or_default();
    let periode = crate::kuota::periode_sekarang();
    let pemakaian = PemakaianBulanan::query()
        .filter(PemakaianBulanan::periode.eq(periode.clone()))
        .get()
        .await
        .unwrap_or_default();
    let pendaftaran = setelan_pendaftaran().await;
    let allowlist: Vec<String> = pendaftaran["email_diizinkan"]
        .as_array()
        .map(|a| a.iter().filter_map(|e| e.as_str().map(str::to_lowercase)).collect())
        .unwrap_or_default();
    let terbuka = pendaftaran["mode"] == "terbuka";
    let punya: std::collections::HashSet<u64> = anggota.iter().map(|a| a.user_id).collect();
    let belum_punya: Vec<&User> = users
        .iter()
        .filter(|u| !adalah_superadmin_platform(u) && !punya.contains(&u.id))
        .collect();
    let menunggu = belum_punya
        .iter()
        .filter(|u| !terbuka && !allowlist.contains(&u.email.to_lowercase()))
        .count();
    let harga_paket = |u: &Usaha| -> Option<i64> {
        u.paket_id
            .and_then(|pid| paket.iter().find(|p| p.id == pid))
            .and_then(|p| p.harga_bulanan)
    };
    let aktif: Vec<&Usaha> = usaha.iter().filter(|u| u.status_tenant == "aktif").collect();
    let mrr_diketahui: i64 = aktif.iter().filter_map(|u| harga_paket(u)).sum();
    let aktif_tanpa_harga = aktif.iter().filter(|u| harga_paket(u).is_none()).count();
    let berakhir = |u: &Usaha| -> Option<i64> {
        if u.status_tenant == "trial" {
            u.trial_berakhir_pada
        } else {
            u.langganan_berakhir_pada
        }
        .map(|t| t.as_second())
    };
    let jatuh_tempo_30 = usaha
        .iter()
        .filter(|u| u.aktif && u.status_tenant != "ditangguhkan")
        .filter(|u| berakhir(u).is_some_and(|b| b <= now + 30 * 86_400))
        .count();
    let terbit: Vec<&Invoice> = invoice.iter().filter(|i| i.status == "terbit").collect();
    let lunas: Vec<&Invoice> = invoice.iter().filter(|i| i.status == "lunas").collect();
    balasan::ok(json!({
        "waktu_server": now,
        "periode": periode,
        "pengguna": {
            "total": users.len(),
            "superadmin": users.iter().filter(|u| adalah_superadmin_platform(u)).count(),
            "belum_punya_usaha": belum_punya.len(),
            "menunggu_persetujuan": menunggu,
            "ditangguhkan": users.iter().filter(|u| u.status == "ditangguhkan").count(),
            "baru_7_hari": users.iter().filter(|u| u.created_at.as_second() >= now - 7 * 86_400).count(),
        },
        "tenant": {
            "total": usaha.len(),
            "trial_aktif": usaha.iter().filter(|u| u.status_tenant == "trial" && u.trial_berakhir_pada.map(|t| t.as_second()).unwrap_or(0) > now).count(),
            "aktif": aktif.len(),
            "tunggakan": usaha.iter().filter(|u| u.status_tenant == "tunggakan").count(),
            "ditangguhkan": usaha.iter().filter(|u| u.status_tenant == "ditangguhkan").count(),
            "mode_terbatas": usaha.iter().filter(|u| crate::kuota::terbatas(u, now)).count(),
            "jatuh_tempo_30_hari": jatuh_tempo_30,
            "wa_terverifikasi": usaha.iter().filter(|u| u.wa_terverifikasi_pada.is_some()).count(),
        },
        "keuangan": {
            "mrr_diketahui": mrr_diketahui,
            "tenant_aktif_tanpa_harga": aktif_tanpa_harga,
            "paket_tanpa_harga": paket.iter().filter(|p| p.aktif && p.harga_bulanan.is_none()).count(),
            "invoice_terbit": terbit.len(),
            "invoice_terbit_jumlah": terbit.iter().filter_map(|i| i.jumlah).sum::<i64>(),
            "invoice_terbit_tanpa_jumlah": terbit.iter().filter(|i| i.jumlah.is_none()).count(),
            "invoice_lunas_total": lunas.iter().filter_map(|i| i.jumlah).sum::<i64>(),
            "invoice_lunas_jumlah": lunas.len(),
        },
        "operasional": {
            "nomor_total": nomor.len(),
            "nomor_terhubung": nomor.iter().filter(|n| n.status == "terhubung").count(),
            "nomor_aktif": nomor.iter().filter(|n| n.aktif).count(),
            "tiket_terbuka": tiket.iter().filter(|t| t.status != "selesai").count(),
            "pesan_masuk_bulan_ini": pemakaian.iter().map(|r| r.pesan_masuk).sum::<i64>(),
            "pesan_keluar_bulan_ini": pemakaian.iter().map(|r| r.pesan_keluar).sum::<i64>(),
            "panggilan_ai_bulan_ini": pemakaian.iter().map(|r| r.panggilan_ai).sum::<i64>(),
        },
        "sistem": {
            "mode_pendaftaran": pendaftaran["mode"],
            "allowlist": allowlist.len(),
        },
    }))
    .into_response()
}

/// `GET /api/platform/funnel` — analitik funnel sederhana dari data nyata.
pub async fn funnel(auth: Auth<User>) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = platform(&akses) {
        return r;
    }
    let users = User::query().get().await.unwrap_or_default();
    let anggota = AnggotaUsaha::query().get().await.unwrap_or_default();
    let usaha = Usaha::query().get().await.unwrap_or_default();
    let punya: std::collections::HashSet<u64> = anggota.iter().map(|a| a.user_id).collect();
    let sekarang = sekarang();
    let terdaftar = users.iter().filter(|u| !adalah_superadmin_platform(u)).count();
    let menunggu = users
        .iter()
        .filter(|u| !adalah_superadmin_platform(u) && !punya.contains(&u.id))
        .count();
    balasan::ok(json!({
        "terdaftar": terdaftar,
        "menunggu_persetujuan": menunggu,
        "punya_usaha": terdaftar - menunggu,
        "usaha_dibuat": usaha.len(),
        "trial_aktif": usaha.iter().filter(|u| u.status_tenant == "trial" && u.trial_berakhir_pada.map(|t| t.as_second()).unwrap_or(0) > sekarang).count(),
        "aktif_berbayar": usaha.iter().filter(|u| u.status_tenant == "aktif").count(),
        "kedaluwarsa": usaha.iter().filter(|u| {
            (u.status_tenant == "trial" && u.trial_berakhir_pada.map(|t| t.as_second()).unwrap_or(0) <= sekarang)
                || u.status_tenant == "tunggakan"
        }).count(),
        "ditangguhkan": usaha.iter().filter(|u| u.status_tenant == "ditangguhkan").count(),
    }))
    .into_response()
}

#[laravel::input]
#[validate(anyone)]
pub struct BuatInvoice {
    #[validate(required)]
    pub usaha_id: u64,
    pub paket_id: Option<u64>,
    pub hari: Option<i64>,
    pub jumlah: Option<i64>,
    pub catatan: Option<String>,
}

/// `POST /api/platform/invoice` — invoice manual tercatat (tanpa gateway).
pub async fn invoice_store(auth: Auth<User>, Valid(input): Valid<BuatInvoice>) -> Response {
    use laravel::model::create;
    let akses = akses_login!(auth);
    if let Err(r) = platform(&akses) {
        return r;
    }
    let usaha = match Usaha::find(input.usaha_id).await {
        Ok(Some(u)) => u,
        _ => return balasan::galat(404, "Usaha tidak ditemukan"),
    };
    let hari = input.hari.unwrap_or(30).clamp(1, 3650);
    let now = sekarang();
    let nomor = format!("INV-{}-{}", now, input.usaha_id);
    let paket_id = input.paket_id.or(usaha.paket_id);
    let jumlah = match input.jumlah {
        Some(j) => Some(j),
        None => match paket_id {
            Some(pid) => Paket::find(pid).await.ok().flatten().and_then(|p| p.harga_bulanan),
            None => None,
        },
    };
    match create!(crate::models::Invoice {
        nomor: nomor.as_str(),
        usaha_id: input.usaha_id,
        paket_id: paket_id,
        periode_mulai: dari_epoch(now),
        periode_selesai: dari_epoch(now + hari * 86_400),
        jumlah: jumlah,
        status: "terbit",
        catatan: input.catatan.as_deref(),
    })
    .await
    {
        Ok(inv) => {
            crate::audit::catat(&akses, "platform.invoice_buat", Some(input.usaha_id), Some(("invoice", inv.id)), None).await;
            (laravel::http::StatusCode::CREATED, balasan::ok(invoice_json(&inv))).into_response()
        }
        Err(_) => balasan::galat(500, "Invoice tidak bisa disimpan"),
    }
}

fn invoice_json(inv: &crate::models::Invoice) -> serde_json::Value {
    json!({
        "id": inv.id, "nomor": inv.nomor, "usaha_id": inv.usaha_id,
        "paket_id": inv.paket_id, "jumlah": inv.jumlah, "status": inv.status,
        "periode_mulai": inv.periode_mulai.as_second(),
        "periode_selesai": inv.periode_selesai.as_second(),
        "dibayar_pada": inv.dibayar_pada.map(|t| t.as_second()),
        "catatan": inv.catatan,
    })
}

/// `GET /api/platform/invoice`
pub async fn invoice_index(auth: Auth<User>) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = platform(&akses) {
        return r;
    }
    let semua = crate::models::Invoice::query()
        .order_by(crate::models::Invoice::id.desc())
        .get()
        .await
        .unwrap_or_default();
    balasan::ok(json!({ "items": semua.iter().take(100).map(invoice_json).collect::<Vec<_>>() })).into_response()
}

#[laravel::input]
#[validate(anyone)]
pub struct UbahInvoice {
    #[validate(required)]
    pub status: String,
}

/// `PATCH /api/platform/invoice/{id}` — tandai lunas/batal (manual).
pub async fn invoice_update(auth: Auth<User>, Params(id): Params<u64>, Valid(input): Valid<UbahInvoice>) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = platform(&akses) {
        return r;
    }
    if !["terbit", "lunas", "batal"].contains(&input.status.as_str()) {
        return balasan::galat(422, "status harus terbit, lunas, atau batal");
    }
    match crate::models::Invoice::find(id).await {
        Ok(Some(mut inv)) => {
            let dibayar = if input.status == "lunas" { Some(laravel::now().into()) } else { inv.dibayar_pada };
            if update!(inv { status: input.status.as_str(), dibayar_pada: dibayar }).await.is_err() {
                return balasan::galat(500, "Invoice tidak bisa disimpan");
            }
            crate::audit::catat(&akses, "platform.invoice_ubah", Some(inv.usaha_id), Some(("invoice", id)), Some(json!({ "status": input.status }))).await;
            balasan::ok(invoice_json(&inv)).into_response()
        }
        Ok(_) => balasan::galat(404, "Invoice tidak ditemukan"),
        Err(_) => balasan::galat(500, "Invoice tidak bisa dibaca"),
    }
}

/// `GET /api/platform/tiket` — helpdesk minimal.
pub async fn tiket_index(auth: Auth<User>) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = platform(&akses) {
        return r;
    }
    let semua = crate::models::TiketBantuan::query()
        .order_by(crate::models::TiketBantuan::id.desc())
        .get()
        .await
        .unwrap_or_default();
    let items: Vec<_> = semua
        .iter()
        .take(100)
        .map(|t| json!({
            "id": t.id, "nama": t.nama, "email": t.email, "subjek": t.subjek,
            "pesan": t.pesan, "status": t.status, "dibuat_pada": t.created_at.as_second(),
        }))
        .collect();
    balasan::ok(json!({ "items": items })).into_response()
}

#[laravel::input]
#[validate(anyone)]
pub struct UbahTiket {
    #[validate(required)]
    pub status: String,
}

pub async fn tiket_update(auth: Auth<User>, Params(id): Params<u64>, Valid(input): Valid<UbahTiket>) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = platform(&akses) {
        return r;
    }
    if !["baru", "diproses", "selesai"].contains(&input.status.as_str()) {
        return balasan::galat(422, "status harus baru, diproses, atau selesai");
    }
    match crate::models::TiketBantuan::find(id).await {
        Ok(Some(mut t)) => {
            if update!(t { status: input.status.as_str() }).await.is_err() {
                return balasan::galat(500, "Tiket tidak bisa disimpan");
            }
            balasan::ok(json!({ "id": id, "status": input.status })).into_response()
        }
        Ok(_) => balasan::galat(404, "Tiket tidak ditemukan"),
        Err(_) => balasan::galat(500, "Tiket tidak bisa dibaca"),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct UbahHargaPaket {
    pub harga_bulanan: Option<i64>,
}

/// `PATCH /api/platform/paket/{id}` — harga dapat dikonfigurasi superadmin;
/// kosong = tampil "Hubungi admin" (tidak mengarang angka).
pub async fn paket_update(auth: Auth<User>, Params(id): Params<u64>, Valid(input): Valid<UbahHargaPaket>) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = platform(&akses) {
        return r;
    }
    if input.harga_bulanan.is_some_and(|h| h < 0) {
        return balasan::galat(422, "Harga tidak boleh negatif");
    }
    match Paket::find(id).await {
        Ok(Some(mut p)) => {
            if update!(p { harga_bulanan: input.harga_bulanan }).await.is_err() {
                return balasan::galat(500, "Paket tidak bisa disimpan");
            }
            crate::audit::catat(&akses, "platform.paket_harga", None, Some(("paket", id)), Some(json!({ "harga_bulanan": input.harga_bulanan }))).await;
            balasan::ok(json!({ "id": id, "harga_bulanan": input.harga_bulanan })).into_response()
        }
        Ok(_) => balasan::galat(404, "Paket tidak ditemukan"),
        Err(_) => balasan::galat(500, "Paket tidak bisa dibaca"),
    }
}

#[laravel::input]
#[validate(anyone)]
pub struct VerifikasiWa {
    #[validate(required)]
    pub terverifikasi: bool,
}

/// `POST /api/platform/tenant/{id}/verifikasi-wa`
pub async fn verifikasi_wa(auth: Auth<User>, Params(id): Params<u64>, Valid(input): Valid<VerifikasiWa>) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = platform(&akses) {
        return r;
    }
    match Usaha::find(id).await {
        Ok(Some(mut u)) => {
            let nilai: Option<laravel::time::Timestamp> =
                if input.terverifikasi { Some(laravel::now().into()) } else { None };
            if update!(u { wa_terverifikasi_pada: nilai }).await.is_err() {
                return balasan::galat(500, "Usaha tidak bisa disimpan");
            }
            crate::audit::catat(&akses, "platform.verifikasi_wa", Some(id), Some(("usaha", id)), Some(json!({ "terverifikasi": input.terverifikasi }))).await;
            balasan::ok(json!({ "id": id, "wa_terverifikasi": input.terverifikasi })).into_response()
        }
        Ok(_) => balasan::galat(404, "Usaha tidak ditemukan"),
        Err(_) => balasan::galat(500, "Usaha tidak bisa dibaca"),
    }
}

/// `POST /api/platform/pengingat/sapu` — jalankan sapuan pengingat manual.
pub async fn pengingat_sapu(auth: Auth<User>) -> Response {
    let akses = akses_login!(auth);
    if let Err(r) = platform(&akses) {
        return r;
    }
    let dibuat = crate::notifikasi::sapu_pengingat().await;
    balasan::ok(json!({ "pengingat_baru": dibuat })).into_response()
}
