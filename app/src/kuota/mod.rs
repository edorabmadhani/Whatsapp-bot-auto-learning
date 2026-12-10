//! Paket, limit, dan pemakaian tenant (Fase 3).
//!
//! Kebijakan mode terbatas (tenant trial/langganan kedaluwarsa, tunggakan,
//! atau ditangguhkan): data tetap bisa dibaca dan diekspor; auto-reply dan
//! pengiriman pesan berhenti; pesan masuk tetap dicatat; pembuatan nomor,
//! dokumen, grup, dan anggota baru ditolak. Tidak ada data yang dihapus.

use laravel::model::{create, update};
use serde_json::{Value, json};

use crate::models::{AnggotaUsaha, DokumenPengetahuan, Grup, Nomor, Paket, PemakaianBulanan, Usaha};

/// Alasan penolakan fitur berbayar; dipetakan ke HTTP 402 oleh handler.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ditolak(pub String);

pub fn sekarang_detik() -> i64 {
    laravel::now().timestamp().as_second()
}

/// Periode `YYYY-MM` (zona WIB, UTC+7 tetap) dari epoch detik.
pub fn periode_dari(epoch: i64) -> String {
    let hari = (epoch + 7 * 3600).div_euclid(86_400);
    // Algoritma civil-from-days (Howard Hinnant).
    let z = hari + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let bulan = if mp < 10 { mp + 3 } else { mp - 9 };
    let tahun = if bulan <= 2 { y + 1 } else { y };
    format!("{tahun:04}-{bulan:02}")
}

pub fn periode_sekarang() -> String {
    periode_dari(sekarang_detik())
}

/// Tenant dalam mode terbatas? Murni terhadap data `usaha` dan waktu.
pub fn terbatas(u: &Usaha, sekarang: i64) -> bool {
    match u.status_tenant.as_str() {
        "ditangguhkan" | "tunggakan" => true,
        "trial" => u.trial_berakhir_pada.is_none_or(|t| t.as_second() < sekarang),
        // `aktif`: tanpa tanggal berakhir = berlaku (data pemilik lama).
        _ => u.langganan_berakhir_pada.is_some_and(|t| t.as_second() < sekarang),
    }
}

pub fn alasan_terbatas(u: &Usaha) -> String {
    match u.status_tenant.as_str() {
        "ditangguhkan" => "Usaha ditangguhkan. Hubungi admin platform.".to_owned(),
        "tunggakan" => "Langganan menunggak. Data tetap aman dan bisa dibaca; hubungi admin untuk memperpanjang.".to_owned(),
        _ => "Masa aktif usaha berakhir (mode terbatas). Data tetap aman dan bisa dibaca atau diekspor; hubungi admin untuk memperpanjang.".to_owned(),
    }
}

pub async fn paket_usaha(u: &Usaha) -> Option<Paket> {
    if let Some(id) = u.paket_id {
        if let Ok(Some(p)) = Paket::find(id).await {
            return Some(p);
        }
    }
    Paket::berdasarkan_nama("Starter").await.ok().flatten()
}

async fn muat_usaha(usaha_id: u64) -> Result<Usaha, Ditolak> {
    match Usaha::find(usaha_id).await {
        Ok(Some(u)) => Ok(u),
        _ => Err(Ditolak("Usaha tidak ditemukan".to_owned())),
    }
}

/// Fitur berbayar (kirim, auto-reply, tambah sumber daya) hanya untuk
/// tenant yang tidak dalam mode terbatas.
pub async fn pastikan_aktif(usaha_id: u64) -> Result<Usaha, Ditolak> {
    let u = muat_usaha(usaha_id).await?;
    if terbatas(&u, sekarang_detik()) {
        return Err(Ditolak(alasan_terbatas(&u)));
    }
    Ok(u)
}

/// Pasang `Some(usaha)` bila ada; objek tanpa usaha (data platform) lolos.
pub async fn pastikan_aktif_opt(usaha_id: Option<u64>) -> Result<(), Ditolak> {
    match usaha_id {
        Some(id) => pastikan_aktif(id).await.map(|_| ()),
        None => Ok(()),
    }
}

fn lewat(nama: &str, limit: i64) -> Ditolak {
    Ditolak(format!("Batas paket tercapai: maksimal {limit} {nama}. Naikkan paket untuk menambah."))
}

pub async fn jumlah_nomor(usaha_id: u64) -> i64 {
    Nomor::query()
        .filter(Nomor::usaha_id.eq(usaha_id))
        .count()
        .await
        .unwrap_or(0) as i64
}

pub async fn jumlah_anggota(usaha_id: u64) -> i64 {
    AnggotaUsaha::query()
        .filter(AnggotaUsaha::usaha_id.eq(usaha_id) & AnggotaUsaha::status.eq("aktif"))
        .count()
        .await
        .unwrap_or(0) as i64
}

pub async fn jumlah_dokumen(usaha_id: u64) -> i64 {
    DokumenPengetahuan::query()
        .filter(DokumenPengetahuan::usaha_id.eq(usaha_id))
        .count()
        .await
        .unwrap_or(0) as i64
}

pub async fn jumlah_grup(usaha_id: u64) -> i64 {
    Grup::query().filter(Grup::usaha_id.eq(usaha_id)).count().await.unwrap_or(0) as i64
}

/// Boleh menambah satu nomor? (aktif + di bawah limit paket)
pub async fn cek_nomor(usaha_id: u64) -> Result<(), Ditolak> {
    let u = pastikan_aktif(usaha_id).await?;
    let Some(p) = paket_usaha(&u).await else { return Ok(()) };
    if jumlah_nomor(usaha_id).await >= p.limit_nomor {
        return Err(lewat("nomor", p.limit_nomor));
    }
    Ok(())
}

pub async fn cek_anggota(usaha_id: u64) -> Result<(), Ditolak> {
    let u = pastikan_aktif(usaha_id).await?;
    let Some(p) = paket_usaha(&u).await else { return Ok(()) };
    if jumlah_anggota(usaha_id).await >= p.limit_anggota {
        return Err(lewat("anggota", p.limit_anggota));
    }
    Ok(())
}

pub async fn cek_dokumen(usaha_id: u64) -> Result<(), Ditolak> {
    let u = pastikan_aktif(usaha_id).await?;
    let Some(p) = paket_usaha(&u).await else { return Ok(()) };
    if jumlah_dokumen(usaha_id).await >= p.limit_dokumen {
        return Err(lewat("dokumen", p.limit_dokumen));
    }
    Ok(())
}

pub async fn cek_grup(usaha_id: u64) -> Result<(), Ditolak> {
    let u = pastikan_aktif(usaha_id).await?;
    let Some(p) = paket_usaha(&u).await else { return Ok(()) };
    if jumlah_grup(usaha_id).await >= p.limit_grup {
        return Err(lewat("grup", p.limit_grup));
    }
    Ok(())
}

pub async fn pemakaian(usaha_id: u64, periode: &str) -> Option<PemakaianBulanan> {
    PemakaianBulanan::first_where(
        PemakaianBulanan::usaha_id.eq(usaha_id) & PemakaianBulanan::periode.eq(periode),
    )
    .await
    .ok()
    .flatten()
}

/// Boleh memanggil AI? Limit bulanan hanya berlaku untuk provider
/// platform (`provider_platform = true`); BYOK memakai kunci tenant sendiri.
pub async fn cek_ai(usaha_id: u64, provider_platform: bool) -> Result<(), Ditolak> {
    let u = pastikan_aktif(usaha_id).await?;
    if !provider_platform {
        return Ok(());
    }
    let Some(p) = paket_usaha(&u).await else { return Ok(()) };
    let dipakai = pemakaian(usaha_id, &periode_sekarang()).await.map(|r| r.panggilan_ai).unwrap_or(0);
    if dipakai >= p.limit_ai_per_bulan {
        return Err(Ditolak(format!(
            "Kuota AI platform bulan ini habis ({} panggilan). Gunakan provider AI sendiri atau naikkan paket.",
            p.limit_ai_per_bulan
        )));
    }
    Ok(())
}

/// Satu langkah untuk jalur AI non-HTTP (worker, auto-reply): cek mode
/// terbatas + kuota provider platform, lalu catat pemakaian. Err = pesan
/// siap tampil.
pub async fn pakai_ai(usaha_id: u64, provider: &crate::models::ProviderAi) -> Result<(), String> {
    cek_ai(usaha_id, provider.usaha_id.is_none()).await.map_err(|d| d.0)?;
    catat_ai(usaha_id, 0).await;
    Ok(())
}

#[derive(Clone, Copy)]
enum Jenis {
    Masuk,
    Keluar,
    Ai,
}

async fn tambah(usaha_id: u64, jenis: Jenis, token: i64) {
    let periode = periode_sekarang();
    match pemakaian(usaha_id, &periode).await {
        Some(mut r) => {
            let (masuk, keluar, ai, tok) = (
                r.pesan_masuk + i64::from(matches!(jenis, Jenis::Masuk)),
                r.pesan_keluar + i64::from(matches!(jenis, Jenis::Keluar)),
                r.panggilan_ai + i64::from(matches!(jenis, Jenis::Ai)),
                r.token_ai + token,
            );
            let _ = update!(r {
                pesan_masuk: masuk,
                pesan_keluar: keluar,
                panggilan_ai: ai,
                token_ai: tok
            })
            .await;
        }
        None => {
            let _ = create!(PemakaianBulanan {
                usaha_id: usaha_id,
                periode: periode.as_str(),
                pesan_masuk: i64::from(matches!(jenis, Jenis::Masuk)),
                pesan_keluar: i64::from(matches!(jenis, Jenis::Keluar)),
                panggilan_ai: i64::from(matches!(jenis, Jenis::Ai)),
                token_ai: token,
            })
            .await;
        }
    }
}

pub async fn catat_masuk(usaha_id: Option<u64>) {
    if let Some(id) = usaha_id {
        tambah(id, Jenis::Masuk, 0).await;
    }
}

pub async fn catat_keluar(usaha_id: Option<u64>) {
    if let Some(id) = usaha_id {
        tambah(id, Jenis::Keluar, 0).await;
    }
}

pub async fn catat_ai(usaha_id: u64, token: i64) {
    tambah(usaha_id, Jenis::Ai, token).await;
}

/// Ringkasan paket + sisa kuota untuk panel.
pub async fn ringkasan(u: &Usaha) -> Value {
    let paket = paket_usaha(u).await;
    let periode = periode_sekarang();
    let pakai = pemakaian(u.id, &periode).await;
    let (masuk, keluar, ai, token) = pakai
        .as_ref()
        .map(|r| (r.pesan_masuk, r.pesan_keluar, r.panggilan_ai, r.token_ai))
        .unwrap_or((0, 0, 0, 0));
    let limit_ai = paket.as_ref().map(|p| p.limit_ai_per_bulan);
    json!({
        "usaha_id": u.id,
        "status_tenant": u.status_tenant,
        "mode_terbatas": terbatas(u, sekarang_detik()),
        "alasan_terbatas": if terbatas(u, sekarang_detik()) { Some(alasan_terbatas(u)) } else { None },
        "paket": paket.as_ref().map(|p| json!({
            "id": p.id, "nama": p.nama,
            "limit_nomor": p.limit_nomor, "limit_anggota": p.limit_anggota,
            "limit_ai_per_bulan": p.limit_ai_per_bulan, "limit_dokumen": p.limit_dokumen,
            "limit_grup": p.limit_grup, "harga_bulanan": p.harga_bulanan,
        })),
        "periode": periode,
        "pemakaian": {
            "pesan_masuk": masuk, "pesan_keluar": keluar,
            "panggilan_ai": ai, "token_ai": token,
            "nomor": jumlah_nomor(u.id).await,
            "anggota": jumlah_anggota(u.id).await,
            "dokumen": jumlah_dokumen(u.id).await,
            "grup": jumlah_grup(u.id).await,
        },
        "sisa_ai": limit_ai.map(|l| (l - ai).max(0)),
        "trial_berakhir_pada": u.trial_berakhir_pada.map(|t| t.as_second()),
        "langganan_berakhir_pada": u.langganan_berakhir_pada.map(|t| t.as_second()),
    })
}

#[cfg(test)]
mod tests {
    use super::periode_dari;

    #[test]
    fn periode_wib() {
        // 2026-12-09 00:00 UTC = 07:00 WIB.
        assert_eq!(periode_dari(1_796_774_400), "2026-12");
        // 2026-12-31 18:00 UTC = 2027-01-01 01:00 WIB -> bulan berikutnya.
        assert_eq!(periode_dari(1_798_740_000), "2027-01");
        assert_eq!(periode_dari(0), "1970-01");
    }
}
