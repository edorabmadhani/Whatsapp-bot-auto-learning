//! Tool MCP Jadwal Latihan 24 Jam: `jadwal_latihan_daftar` (baca),
//! `jadwal_latihan_tambah` + `jadwal_latihan_ubah` (tulis),
//! `jadwal_latihan_hapus` (hapus). Validasi + hitung titik jalan
//! berikutnya memakai fungsi yang sama dengan API panel
//! (`latihan::jadwal`), jadi kedua jalur konsisten.

use laravel::model::{create, update};
use serde_json::{Value, json};

use crate::latihan::jadwal::{hitung_berikutnya, validasi};
use crate::models::{JadwalLatihan, Usaha};

fn galat(pesan: &str) -> laravel::Error {
    laravel::Error::msg(pesan.to_owned())
}

fn arg_u64(arg: &Value, kunci: &str) -> laravel::Result<u64> {
    arg.get(kunci)
        .and_then(Value::as_u64)
        .ok_or_else(|| galat(&format!("argumen {kunci} wajib berupa angka")))
}

fn arg_str<'a>(arg: &'a Value, kunci: &str) -> Option<&'a str> {
    arg.get(kunci)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn ringkas(j: &JadwalLatihan) -> Value {
    json!({
        "id": j.id, "usaha_id": j.usaha_id, "mode": j.mode, "topik": j.topik,
        "jumlah_giliran": j.jumlah_giliran, "jenis": j.jenis,
        "interval_jam": j.interval_jam, "jam_harian": j.jam_harian,
        "aktif": j.aktif, "kegagalan_beruntun": j.kegagalan_beruntun,
        "terakhir_jalan_pada": j.terakhir_jalan_pada.as_ref().map(|t| t.as_second()),
        "berikutnya_jalan_pada": j.berikutnya_jalan_pada.as_ref().map(|t| t.as_second()),
    })
}

fn cap_dari(epoch: i64) -> laravel::time::Timestamp {
    laravel::time::Timestamp::from_second(epoch).unwrap_or_else(|_| laravel::now().into())
}

fn berikutnya_baru(
    jenis: &str,
    interval_jam: Option<i64>,
    jam_harian: Option<&str>,
    aktif: bool,
) -> Option<laravel::time::Timestamp> {
    if !aktif {
        return None;
    }
    let sekarang = laravel::now().timestamp().as_second();
    hitung_berikutnya(jenis, interval_jam, jam_harian, sekarang).map(cap_dari)
}

pub async fn jadwal_latihan_daftar(arg: Value) -> laravel::Result<Value> {
    let batas = arg.get("batas").and_then(Value::as_u64).unwrap_or(20).clamp(1, 100);
    let mut q = JadwalLatihan::query();
    if let Some(uid) = arg.get("usaha_id").and_then(Value::as_u64) {
        q = q.filter(JadwalLatihan::usaha_id.eq(uid));
    }
    let total = q.count().await?;
    let rows = q.order_by(JadwalLatihan::id.asc()).limit(batas).get().await?;
    Ok(json!({
        "total": total,
        "jadwal": rows.iter().map(ringkas).collect::<Vec<_>>(),
    }))
}

pub async fn jadwal_latihan_tambah(arg: Value) -> laravel::Result<Value> {
    let usaha_id = arg_u64(&arg, "usaha_id")?;
    let mode = arg_str(&arg, "mode").unwrap_or("latihan");
    let jenis = arg_str(&arg, "jenis").unwrap_or("interval");
    let interval_jam = arg.get("interval_jam").and_then(Value::as_i64);
    let jam_harian = arg_str(&arg, "jam_harian");
    let jumlah = arg.get("jumlah_giliran").and_then(Value::as_i64).unwrap_or(5);
    validasi(mode, jenis, interval_jam, jam_harian, jumlah).map_err(|p| galat(&p))?;
    if Usaha::find(usaha_id).await?.is_none() {
        return Err(galat("usaha tidak ditemukan"));
    }
    let aktif = arg.get("aktif").and_then(Value::as_bool).unwrap_or(true);
    let j = create!(JadwalLatihan {
        usaha_id: usaha_id,
        mode: mode,
        topik: arg_str(&arg, "topik"),
        jumlah_giliran: jumlah,
        jenis: jenis,
        interval_jam: if jenis == "interval" { interval_jam } else { None },
        jam_harian: if jenis == "harian" { jam_harian } else { None },
        aktif: aktif,
        berikutnya_jalan_pada: berikutnya_baru(jenis, interval_jam, jam_harian, aktif),
    })
    .await?;
    Ok(ringkas(&j))
}

pub async fn jadwal_latihan_ubah(arg: Value) -> laravel::Result<Value> {
    let id = arg_u64(&arg, "jadwal_id")?;
    let mut j = JadwalLatihan::find(id)
        .await?
        .ok_or_else(|| galat("jadwal latihan tidak ditemukan"))?;
    let mode = arg_str(&arg, "mode").unwrap_or(&j.mode).to_owned();
    let jenis = arg_str(&arg, "jenis").unwrap_or(&j.jenis).to_owned();
    let interval_jam = arg.get("interval_jam").and_then(Value::as_i64).or(j.interval_jam);
    let jam_harian = arg_str(&arg, "jam_harian")
        .or(j.jam_harian.as_deref())
        .map(str::to_owned);
    let jumlah = arg
        .get("jumlah_giliran")
        .and_then(Value::as_i64)
        .unwrap_or(j.jumlah_giliran);
    validasi(&mode, &jenis, interval_jam, jam_harian.as_deref(), jumlah).map_err(|p| galat(&p))?;
    let pola_berubah =
        mode != j.mode || jenis != j.jenis || interval_jam != j.interval_jam || jam_harian != j.jam_harian;
    let aktif_baru = arg.get("aktif").and_then(Value::as_bool).unwrap_or(j.aktif);
    let diaktifkan = aktif_baru && !j.aktif;
    let topik_baru: Option<String> = arg_str(&arg, "topik").map(str::to_owned).or_else(|| j.topik.clone());
    update!(j {
        mode: mode.as_str(),
        topik: topik_baru.as_deref(),
        jumlah_giliran: jumlah,
        jenis: jenis.as_str(),
        interval_jam: if jenis == "interval" { interval_jam } else { None },
        jam_harian: if jenis == "harian" { jam_harian.as_deref() } else { None },
        aktif: aktif_baru,
    })
    .await?;
    if pola_berubah || diaktifkan {
        let b = berikutnya_baru(&jenis, interval_jam, jam_harian.as_deref(), aktif_baru);
        update!(j {
            berikutnya_jalan_pada: b
        })
        .await?;
    }
    Ok(ringkas(&j))
}

pub async fn jadwal_latihan_hapus(arg: Value) -> laravel::Result<Value> {
    let id = arg_u64(&arg, "jadwal_id")?;
    let j = JadwalLatihan::find(id)
        .await?
        .ok_or_else(|| galat("jadwal latihan tidak ditemukan"))?;
    j.delete().await?;
    Ok(json!({ "terhapus": true, "id": id }))
}
