//! Rate limit sederhana berjendela-geser di memori (Fase 4). Cukup untuk
//! satu proses web WaBotLearning di VM Muse; state hilang saat restart (aman:
//! hanya melonggarkan sesaat). Kunci disusun pemanggil, mis.
//! `login:<ip>`, `kirim:<nomor_id>`, `ai:<usaha_id>`, `upload:<usaha_id>`.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

static CATATAN: OnceLock<Mutex<HashMap<String, Vec<Instant>>>> = OnceLock::new();

fn catatan() -> &'static Mutex<HashMap<String, Vec<Instant>>> {
    CATATAN.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Catat satu percobaan; `true` bila masih di bawah `maks` dalam `jendela`.
/// Percobaan yang ditolak tidak menambah hitungan.
pub fn izinkan(kunci: &str, maks: usize, jendela: Duration) -> bool {
    let sekarang = Instant::now();
    let mut peta = catatan().lock().unwrap_or_else(|e| e.into_inner());
    if peta.len() > 10_000 {
        peta.retain(|_, v| v.last().is_some_and(|t| sekarang.duration_since(*t) < Duration::from_secs(3600)));
    }
    let daftar = peta.entry(kunci.to_owned()).or_default();
    daftar.retain(|t| sekarang.duration_since(*t) < jendela);
    if daftar.len() >= maks {
        return false;
    }
    daftar.push(sekarang);
    true
}

/// Hapus semua catatan satu kunci (mis. login sukses). Dipakai tes.
pub fn reset(kunci: &str) {
    catatan().lock().unwrap_or_else(|e| e.into_inner()).remove(kunci);
}

/// Batas bawaan per kelompok aksi.
pub mod bawaan {
    use std::time::Duration;

    pub const LOGIN: (usize, Duration) = (20, Duration::from_secs(600));
    pub const UNDANGAN: (usize, Duration) = (20, Duration::from_secs(3600));
    pub const UPLOAD: (usize, Duration) = (30, Duration::from_secs(600));
    pub const AI: (usize, Duration) = (60, Duration::from_secs(60));
    /// Kirim manual/otomatis per nomor (batas kecepatan anti-ban).
    pub const KIRIM_NOMOR: (usize, Duration) = (30, Duration::from_secs(60));
    pub const PENDAFTARAN: (usize, Duration) = (5, Duration::from_secs(3600));
}

/// Penjaga SSRF untuk URL yang diisi tenant (sumber data): hanya http(s)
/// ke host publik. Menolak localhost, host satu-label (nama service
/// container), `.local/.internal`, dan IP literal privat/loopback/link-local
/// (termasuk metadata cloud 169.254.169.254). Pemeriksaan sintaktis: tidak
/// me-resolve DNS, jadi rebinding tetap perlu pagar jaringan di host.
pub fn url_publik(url: &str) -> Result<(), &'static str> {
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

    let url = url.trim();
    let sisa = if let Some(s) = url.strip_prefix("https://") {
        s
    } else if let Some(s) = url.strip_prefix("http://") {
        s
    } else {
        return Err("URL harus diawali http:// atau https://");
    };
    let otoritas = sisa.split(['/', '?', '#']).next().unwrap_or("");
    if otoritas.contains('@') {
        return Err("URL tidak boleh memuat kredensial");
    }
    let host = if let Some(v6) = otoritas.strip_prefix('[') {
        v6.split(']').next().unwrap_or("")
    } else {
        otoritas.split(':').next().unwrap_or("")
    }
    .trim_end_matches('.')
    .to_lowercase();
    if host.is_empty() {
        return Err("URL tidak punya host");
    }
    let ditolak = "Alamat URL tidak diizinkan (hanya host publik)";
    if let Ok(ip) = host.parse::<IpAddr>() {
        let privat = match ip {
            IpAddr::V4(a) => {
                a.is_loopback()
                    || a.is_private()
                    || a.is_link_local()
                    || a.is_unspecified()
                    || a.is_broadcast()
                    || a.octets()[0] == 0
                    || (a.octets()[0] == 100 && (64..128).contains(&a.octets()[1]))
            }
            IpAddr::V6(a) => {
                a.is_loopback()
                    || a.is_unspecified()
                    || (a.segments()[0] & 0xfe00) == 0xfc00
                    || (a.segments()[0] & 0xffc0) == 0xfe80
                    || a.to_ipv4_mapped().is_some_and(|v4| {
                        v4.is_loopback() || v4.is_private() || v4.is_link_local() || v4 == Ipv4Addr::UNSPECIFIED
                    })
                    || a == Ipv6Addr::LOCALHOST
            }
        };
        return if privat { Err(ditolak) } else { Ok(()) };
    }
    // Bentuk angka/heks/oktal (mis. 2130706433, 0x7f.1) bukan nama domain wajar.
    if host.chars().all(|c| c.is_ascii_digit() || c == '.' || c == 'x') || host.starts_with("0x") {
        return Err(ditolak);
    }
    if !host.contains('.')
        || host == "localhost"
        || host.ends_with(".localhost")
        || host.ends_with(".local")
        || host.ends_with(".internal")
        || host.ends_with(".lan")
        || host.ends_with(".home.arpa")
    {
        return Err(ditolak);
    }
    Ok(())
}

/// Deteksi pola blast: banyak pesan identik ke banyak kontak berbeda dalam
/// jendela pendek. `true` = mencurigakan, kirim harus ditahan.
pub fn pola_blast(kunci_nomor: &str, kontak: &str, isi: &str) -> bool {
    pola_blast_maks(kunci_nomor, kontak, isi, 8)
}

/// Varian dengan ambang kontak berbeda (tenant belum terverifikasi WA
/// memakai ambang lebih ketat).
pub fn pola_blast_maks(kunci_nomor: &str, kontak: &str, isi: &str, kontak_maks: usize) -> bool {
    static SIDIK: OnceLock<Mutex<HashMap<String, Vec<(Instant, String)>>>> = OnceLock::new();
    let sekarang = Instant::now();
    let jendela = Duration::from_secs(300);
    let normal: String = isi.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    let kunci = format!("{kunci_nomor}|{normal}");
    let mut peta = SIDIK.get_or_init(|| Mutex::new(HashMap::new())).lock().unwrap_or_else(|e| e.into_inner());
    if peta.len() > 10_000 {
        peta.clear();
    }
    let daftar = peta.entry(kunci).or_default();
    daftar.retain(|(t, _)| sekarang.duration_since(*t) < jendela);
    if !daftar.iter().any(|(_, k)| k == kontak) {
        daftar.push((sekarang, kontak.to_owned()));
    }
    daftar.len() > kontak_maks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batas_menolak_setelah_maks() {
        let k = "tes-batas-unit";
        reset(k);
        for _ in 0..3 {
            assert!(izinkan(k, 3, Duration::from_secs(60)));
        }
        assert!(!izinkan(k, 3, Duration::from_secs(60)));
        reset(k);
        assert!(izinkan(k, 3, Duration::from_secs(60)));
    }

    #[test]
    fn url_publik_menolak_alamat_internal() {
        for bad in [
            "http://localhost:8080/x",
            "http://127.0.0.1/",
            "http://10.0.0.5/",
            "http://192.168.1.1/",
            "http://172.16.0.1/",
            "http://169.254.169.254/latest/meta-data",
            "http://[::1]/",
            "http://[fd00::1]/",
            "http://[::ffff:127.0.0.1]/",
            "http://2130706433/",
            "http://0x7f.0.0.1/",
            "http://gateway:3000/",
            "http://wabotlearning/",
            "http://db.internal/",
            "http://user:pw@contoh.com/",
            "ftp://contoh.com/",
            "file:///etc/passwd",
            "contoh.com",
            "http://100.64.0.1/",
        ] {
            assert!(url_publik(bad).is_err(), "harus ditolak: {bad}");
        }
        for ok in ["https://api.contoh.com/data", "http://contoh.co.id:8443/x?a=1", "https://8.8.8.8/"] {
            assert!(url_publik(ok).is_ok(), "harus lolos: {ok}");
        }
    }

    #[test]
    fn blast_terdeteksi_pada_pesan_sama_ke_banyak_kontak() {
        let n = "tes-blast-nomor";
        for i in 0..8 {
            assert!(!pola_blast(n, &format!("62811000{i}"), "Promo besar!  hari ini"));
        }
        assert!(pola_blast(n, "628119999", "promo besar! hari ini"));
        assert!(!pola_blast(n, "628118888", "pesan lain berbeda"));
    }
}

/// IP yang tidak boleh dituju fetch tenant (SSRF/DNS rebinding).
pub fn ip_terlarang(ip: std::net::IpAddr) -> bool {
    use std::net::IpAddr;
    match ip {
        IpAddr::V4(a) => {
            let o = a.octets();
            a.is_loopback()
                || a.is_private()
                || a.is_link_local()
                || a.is_unspecified()
                || a.is_broadcast()
                || a.is_multicast()
                || o[0] == 0
                || (o[0] == 100 && (64..128).contains(&o[1]))
                || (o[0] == 192 && o[1] == 0 && o[2] == 0)
                || (o[0] == 192 && o[1] == 0 && o[2] == 2)
                || (o[0] == 198 && o[1] == 51 && o[2] == 100)
                || (o[0] == 203 && o[1] == 0 && o[2] == 113)
                || (o[0] == 198 && (18..20).contains(&o[1]))
                || o[0] >= 240
        }
        IpAddr::V6(a) => {
            let seg = a.segments();
            a.is_loopback()
                || a.is_unspecified()
                || a.is_multicast()
                || (seg[0] & 0xfe00) == 0xfc00
                || (seg[0] & 0xffc0) == 0xfe80
                || (seg[0] == 0x2001 && seg[1] == 0x0db8)
                || (seg[0] == 0x0064 && seg[1] == 0xff9b)
                || a.to_ipv4_mapped().is_some_and(|v4| ip_terlarang(IpAddr::V4(v4)))
        }
    }
}

/// Host + port dari URL http(s) yang sudah lolos `url_publik`.
pub fn host_port(url: &str) -> Option<(String, u16)> {
    let (sisa, bawaan) = if let Some(s) = url.trim().strip_prefix("https://") {
        (s, 443)
    } else if let Some(s) = url.trim().strip_prefix("http://") {
        (s, 80)
    } else {
        return None;
    };
    let otoritas = sisa.split(['/', '?', '#']).next().unwrap_or("");
    if let Some(v6) = otoritas.strip_prefix('[') {
        let (host, rest) = v6.split_once(']')?;
        let port = rest.strip_prefix(':').and_then(|p| p.parse().ok()).unwrap_or(bawaan);
        return Some((host.to_lowercase(), port));
    }
    match otoritas.rsplit_once(':') {
        Some((host, port)) if port.chars().all(|c| c.is_ascii_digit()) && !port.is_empty() => {
            Some((host.trim_end_matches('.').to_lowercase(), port.parse().ok()?))
        }
        _ => Some((otoritas.trim_end_matches('.').to_lowercase(), bawaan)),
    }
}

/// Resolusi DNS + validasi SEMUA jawaban publik (anti DNS rebinding).
/// Kembalikan alamat untuk di-pin ke transport agar tidak ada resolusi kedua.
pub async fn resolusi_publik(url: &str) -> Result<Vec<std::net::SocketAddr>, &'static str> {
    url_publik(url)?;
    let (host, port) = host_port(url).ok_or("URL tidak punya host")?;
    if let Ok(ip) = host.parse::<std::net::IpAddr>() {
        if ip_terlarang(ip) {
            return Err("Alamat URL tidak diizinkan (hanya host publik)");
        }
        return Ok(vec![std::net::SocketAddr::new(ip, port)]);
    }
    let alamat: Vec<std::net::SocketAddr> = tokio::net::lookup_host((host.as_str(), port))
        .await
        .map_err(|_| "Host sumber tidak bisa diresolusi")?
        .collect();
    if alamat.is_empty() || alamat.iter().any(|a| ip_terlarang(a.ip())) {
        return Err("Alamat URL tidak diizinkan (hanya host publik)");
    }
    Ok(alamat)
}

/// Rate limit persisten di SQLite (tahan restart). Jendela tetap per kunci.
/// Gagal DB = fail-closed untuk endpoint sensitif.
pub async fn izinkan_persisten(kunci: &str, maks: usize, jendela: Duration) -> bool {
    use laravel::model::{create, update};
    let sekarang = laravel::now().timestamp().as_second();
    let lebar = jendela.as_secs().max(1) as i64;
    let mulai = sekarang - sekarang.rem_euclid(lebar);
    let ada = crate::models::BatasPersisten::first_where(
        crate::models::BatasPersisten::kunci.eq(kunci),
    )
    .await;
    match ada {
        Ok(Some(mut b)) => {
            if b.jendela_mulai != mulai {
                return update!(b { jendela_mulai: mulai, hitungan: 1, diperbarui_pada: sekarang })
                    .await
                    .is_ok();
            }
            if b.hitungan >= maks as i64 {
                return false;
            }
            let baru = b.hitungan + 1;
            update!(b { hitungan: baru, diperbarui_pada: sekarang }).await.is_ok()
        }
        Ok(None) => create!(crate::models::BatasPersisten {
            kunci: kunci,
            jendela_mulai: mulai,
            hitungan: 1,
            diperbarui_pada: sekarang,
        })
        .await
        .is_ok(),
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests_rebinding {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

    #[test]
    fn ip_terlarang_mencakup_rentang_internal() {
        for ip in [
            IpAddr::V4(Ipv4Addr::new(127, 0, 0, 1)),
            IpAddr::V4(Ipv4Addr::new(169, 254, 169, 254)),
            IpAddr::V4(Ipv4Addr::new(100, 64, 0, 1)),
            IpAddr::V4(Ipv4Addr::new(224, 0, 0, 1)),
            IpAddr::V4(Ipv4Addr::new(240, 0, 0, 1)),
            IpAddr::V6(Ipv6Addr::LOCALHOST),
            IpAddr::V6("fd00::1".parse().unwrap()),
            IpAddr::V6("::ffff:127.0.0.1".parse().unwrap()),
            IpAddr::V6("64:ff9b::a9fe:a9fe".parse().unwrap()),
        ] {
            assert!(ip_terlarang(ip), "harus terlarang: {ip}");
        }
        assert!(!ip_terlarang(IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8))));
    }

    #[test]
    fn host_port_parse() {
        assert_eq!(host_port("https://api.contoh.com/x"), Some(("api.contoh.com".into(), 443)));
        assert_eq!(host_port("http://contoh.co.id:8443/x"), Some(("contoh.co.id".into(), 8443)));
        assert_eq!(host_port("ftp://contoh.com/"), None);
    }
}
