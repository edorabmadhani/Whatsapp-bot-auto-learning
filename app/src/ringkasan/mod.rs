//! Layanan Ringkasan (PRD §4 no.10): hitungan hari ini (batas hari
//! Asia/Jakarta), status semua nomor, report grup menunggu persetujuan.
//! Dipakai bersama oleh handler panel `GET /api/ringkasan` dan tool MCP
//! `ringkasan` — aturannya tidak dobel.

use serde_json::{Value, json};

use crate::models::{Grup, LogAutoreply, Nomor, Percakapan, Pesan, ReportGrup};

/// Epoch detik UTC dari 00:00 WIB (UTC+7 tetap) untuk hari WIB yang
/// memuat `epoch`. Murni, di-unit-test.
pub fn awal_hari_wib(epoch: i64) -> i64 {
    let lokal = epoch + 7 * 3600;
    lokal.div_euclid(86_400) * 86_400 - 7 * 3600
}

/// `lingkup`: id tenant yang boleh dilihat pemanggil; `None` = semua
/// (superadmin platform). Setiap angka dan daftar disaring ke lingkup itu.
pub async fn hitung(lingkup: Option<&[u64]>) -> laravel::Result<Value> {
    let sekarang = laravel::now().timestamp().as_second();
    let mulai = awal_hari_wib(sekarang);
    let selesai = mulai + 86_400;
    let boleh = |uid: Option<u64>| match (lingkup, uid) {
        (None, _) => true,
        (Some(ids), Some(u)) => ids.contains(&u),
        (Some(_), None) => false,
    };

    let percakapan_boleh: std::collections::HashSet<u64> = Percakapan::query()
        .get()
        .await?
        .into_iter()
        .filter(|p| boleh(p.usaha_id))
        .map(|p| p.id)
        .collect();
    let pesan = Pesan::query().get().await?;
    let pesan_masuk = pesan
        .iter()
        .filter(|p| {
            p.arah == "masuk"
                && p.waktu.as_second() >= mulai
                && p.waktu.as_second() < selesai
                && percakapan_boleh.contains(&p.percakapan_id)
        })
        .count();

    let log: Vec<_> = LogAutoreply::query()
        .get()
        .await?
        .into_iter()
        .filter(|l| boleh(l.usaha_id))
        .collect();
    let hitung_keputusan = |nama: &str| {
        log.iter()
            .filter(|l| l.keputusan == nama && l.waktu.as_second() >= mulai && l.waktu.as_second() < selesai)
            .count()
    };

    let mut nomor = Vec::new();
    for n in Nomor::query().order_by(Nomor::id.asc()).get().await? {
        let himpunan = n.himpunan_usaha_id().await;
        if lingkup.is_none() || himpunan.iter().any(|u| boleh(Some(*u))) {
            nomor.push(n);
        }
    }
    let nomor_json: Vec<Value> = nomor
        .iter()
        .map(|n| {
            json!({
                "id": n.id, "nomor": n.nomor, "jalur": n.jalur, "status": n.status,
                "usaha_id": n.usaha_id, "label": n.label, "auto_reply": n.auto_reply,
                "aktif": n.aktif,
            })
        })
        .collect();

    let mut menunggu = Vec::new();
    for r in ReportGrup::query()
        .filter(ReportGrup::status.eq("menunggu"))
        .order_by(ReportGrup::id.desc())
        .get()
        .await?
    {
        let grup = Grup::find(r.grup_id).await.ok().flatten();
        if boleh(grup.as_ref().and_then(|g| g.usaha_id)) {
            menunggu.push(r);
        }
    }
    let mut daftar_menunggu = Vec::new();
    for r in &menunggu {
        let grup = Grup::find(r.grup_id).await.ok().flatten();
        daftar_menunggu.push(json!({
            "id": r.id, "grup_id": r.grup_id,
            "grup_nama": grup.as_ref().map(|g| g.nama.clone()),
            "status": r.status,
            "dibuat_pada": r.dibuat_pada.as_second(),
            "periode_mulai": r.periode_mulai.as_second(),
            "periode_selesai": r.periode_selesai.as_second(),
        }));
    }

    Ok(json!({
        "hari_ini": {
            "pesan_masuk": pesan_masuk,
            "dijawab_bank": hitung_keputusan("bank"),
            "dijawab_ai": hitung_keputusan("ai"),
            "handoff": hitung_keputusan("handoff"),
        },
        "nomor": nomor_json,
        "report_menunggu": {
            "jumlah": menunggu.len(),
            "daftar": daftar_menunggu,
        },
    }))
}

#[cfg(test)]
mod tests {
    use super::awal_hari_wib;

    #[test]
    fn batas_hari_wib() {
        // 1796389200 = 2026-12-04 20:00 WIB -> awal hari 1796317200 (00:00 WIB).
        assert_eq!(awal_hari_wib(1_796_389_200), 1_796_317_200);
        // Tepat 00:00 WIB = awal hari itu sendiri.
        assert_eq!(awal_hari_wib(1_796_317_200), 1_796_317_200);
        // 1796313599 = 2026-12-03 22:59:59 WIB -> awal hari 2026-12-03 00:00 WIB.
        assert_eq!(awal_hari_wib(1_796_313_599), 1_796_230_800);
        // Epoch 0 = 07:00 WIB 1970-01-01 -> awal hari = -25200.
        assert_eq!(awal_hari_wib(0), -25_200);
    }
}
