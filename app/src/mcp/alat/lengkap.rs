//! Tool MCP lengkap PRD §9.5 (selain `ringkasan`). Semua tool memanggil
//! layanan yang sama dengan API panel — tidak ada aturan ganda. Nomor
//! pelanggan selalu tersamar (`samarkan_nomor`). Tool yang mengirim pesan
//! / memposting ke grup wajib `alasan` (juga ditegakkan handler MCP).

use laravel::model::{create, update};
use serde_json::{Value, json};

use super::ringkasan::samarkan_nomor;
use crate::models::{BankJawaban, Grup, Nomor, Percakapan, Pesan, ReportGrup, SesiLatihan, Usaha};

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

fn wajib_alasan(arg: &Value) -> laravel::Result<()> {
    if arg_str(arg, "alasan").is_some() {
        Ok(())
    } else {
        Err(galat("argumen alasan wajib diisi untuk tool ini"))
    }
}

fn nomor_json(n: &Nomor) -> Value {
    json!({
        "id": n.id, "nomor": samarkan_nomor(&n.nomor), "jalur": n.jalur,
        "status": n.status, "usaha_id": n.usaha_id, "label": n.label,
        "auto_reply": n.auto_reply, "dipakai_sistem_lama": n.dipakai_sistem_lama,
        "aktif": n.aktif,
    })
}

fn percakapan_json(p: &Percakapan) -> Value {
    json!({
        "id": p.id, "nomor_id": p.nomor_id, "usaha_id": p.usaha_id,
        "kontak": samarkan_nomor(&p.kontak), "nama_kontak": p.nama_kontak,
        "status_bot": p.status_bot, "jendela_terbuka": p.jendela_terbuka(),
        "terakhir_pesan_pada": p.terakhir_pesan_pada.as_ref().map(|t| t.as_second()),
    })
}

fn bank_json(b: &BankJawaban) -> Value {
    json!({
        "id": b.id, "usaha_id": b.usaha_id, "pemicu": b.pemicu,
        "jawaban": b.jawaban, "kata_unit": b.kata_unit, "aktif": b.aktif,
    })
}

async fn report_json(r: &ReportGrup) -> Value {
    let grup = Grup::find(r.grup_id).await.ok().flatten();
    json!({
        "id": r.id, "grup_id": r.grup_id,
        "grup_nama": grup.as_ref().map(|g| g.nama.clone()),
        "status": r.status, "isi": r.isi,
        "periode_mulai": r.periode_mulai.as_second(),
        "periode_selesai": r.periode_selesai.as_second(),
        "dibuat_pada": r.dibuat_pada.as_second(),
        "dikirim_pada": r.dikirim_pada.as_ref().map(|t| t.as_second()),
        "galat": r.galat,
    })
}

// ---------------- Baca ----------------

pub async fn daftar_nomor(_arg: Value) -> laravel::Result<Value> {
    let semua = Nomor::query().order_by(Nomor::id.asc()).get().await?;
    Ok(json!({ "nomor": semua.iter().map(nomor_json).collect::<Vec<_>>() }))
}

pub async fn daftar_usaha(_arg: Value) -> laravel::Result<Value> {
    let semua = Usaha::query().order_by(Usaha::id.asc()).get().await?;
    Ok(json!({
        "usaha": semua.iter().map(|u| json!({
            "id": u.id, "nama": u.nama, "slug": u.slug, "aktif": u.aktif,
        })).collect::<Vec<_>>()
    }))
}

pub async fn daftar_percakapan(arg: Value) -> laravel::Result<Value> {
    let batas = arg.get("batas").and_then(Value::as_u64).unwrap_or(20).min(100);
    let semua = Percakapan::query()
        .order_by(Percakapan::id.desc())
        .limit(batas)
        .get()
        .await?;
    Ok(json!({ "percakapan": semua.iter().map(percakapan_json).collect::<Vec<_>>() }))
}

pub async fn baca_percakapan(arg: Value) -> laravel::Result<Value> {
    let id = arg_u64(&arg, "percakapan_id")?;
    let p = Percakapan::find(id)
        .await?
        .ok_or_else(|| galat("percakapan tidak ditemukan"))?;
    let pesan = Pesan::query()
        .filter(Pesan::percakapan_id.eq(p.id))
        .order_by(Pesan::id.asc())
        .get()
        .await?;
    let mut data = percakapan_json(&p);
    data["pesan"] = json!(
        pesan
            .iter()
            .map(|m| json!({
                "id": m.id, "arah": m.arah, "isi": m.isi, "waktu": m.waktu.as_second(),
            }))
            .collect::<Vec<_>>()
    );
    Ok(data)
}

pub async fn cari_bank(arg: Value) -> laravel::Result<Value> {
    let kata = arg_str(&arg, "kata").ok_or_else(|| galat("argumen kata wajib diisi"))?;
    let mut q = BankJawaban::query()
        .filter(BankJawaban::pemicu.contains(kata.to_owned()) | BankJawaban::jawaban.contains(kata.to_owned()));
    if let Some(uid) = arg.get("usaha_id").and_then(Value::as_u64) {
        q = q.filter(BankJawaban::usaha_id.eq(uid));
    }
    let semua = q.order_by(BankJawaban::id.asc()).limit(50).get().await?;
    Ok(json!({ "bank": semua.iter().map(bank_json).collect::<Vec<_>>() }))
}

pub async fn daftar_grup(_arg: Value) -> laravel::Result<Value> {
    let semua = Grup::query().order_by(Grup::id.asc()).get().await?;
    let mut daftar = Vec::new();
    for g in &semua {
        let nomor = Nomor::find(g.nomor_id).await.ok().flatten();
        daftar.push(json!({
            "id": g.id, "jid": g.jid, "nama": g.nama, "nomor_id": g.nomor_id,
            "nomor": nomor.as_ref().map(|n| samarkan_nomor(&n.nomor)),
            "usaha_id": g.usaha_id, "direkam": g.direkam,
            "jam_terbit": g.jam_terbit, "aktif": g.aktif,
        }));
    }
    Ok(json!({ "grup": daftar }))
}

pub async fn daftar_report(arg: Value) -> laravel::Result<Value> {
    let mut q = ReportGrup::query();
    if let Some(st) = arg_str(&arg, "status") {
        q = q.filter(ReportGrup::status.eq(st.to_owned()));
    }
    let semua = q.order_by(ReportGrup::id.desc()).limit(50).get().await?;
    let mut daftar = Vec::new();
    for r in &semua {
        daftar.push(report_json(r).await);
    }
    Ok(json!({ "report": daftar }))
}

pub async fn baca_report(arg: Value) -> laravel::Result<Value> {
    let id = arg_u64(&arg, "report_id")?;
    let r = ReportGrup::find(id)
        .await?
        .ok_or_else(|| galat("report tidak ditemukan"))?;
    Ok(report_json(&r).await)
}

pub async fn hasil_latihan(arg: Value) -> laravel::Result<Value> {
    let batas = arg.get("batas").and_then(Value::as_u64).unwrap_or(20).min(100);
    let mut q = SesiLatihan::query();
    if let Some(uid) = arg.get("usaha_id").and_then(Value::as_u64) {
        q = q.filter(SesiLatihan::usaha_id.eq(uid));
    }
    let semua = q.order_by(SesiLatihan::id.desc()).limit(batas).get().await?;
    Ok(json!({
        "latihan": semua.iter().map(|s| json!({
            "id": s.id, "usaha_id": s.usaha_id, "mode": s.mode, "topik": s.topik,
            "status": s.status, "skor": s.skor, "lulus": s.lulus,
            "ringkasan_juri": s.ringkasan_juri, "jumlah_giliran": s.jumlah_giliran,
            "dibuat_pada": s.dibuat_pada.as_second(),
            "selesai_pada": s.selesai_pada.as_ref().map(|t| t.as_second()),
        })).collect::<Vec<_>>()
    }))
}

// ---------------- Ubah ----------------

pub async fn kirim_balasan(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let id = arg_u64(&arg, "percakapan_id")?;
    let isi = arg_str(&arg, "isi").ok_or_else(|| galat("argumen isi wajib diisi"))?;
    let p = Percakapan::find(id)
        .await?
        .ok_or_else(|| galat("percakapan tidak ditemukan"))?;
    let n = Nomor::find(p.nomor_id)
        .await?
        .ok_or_else(|| galat("nomor percakapan tidak ditemukan"))?;
    // Sama persis dengan jalur panel: balas_teks menegakkan jendela 24 jam
    // untuk nomor official.
    let pesan = crate::percakapan::balas_teks(&p, &n, isi)
        .await
        .map_err(|e| galat(&e.pesan()))?;
    Ok(json!({ "terkirim": true, "pesan_id": pesan.id, "percakapan_id": p.id }))
}

async fn ubah_status_bot(arg: Value, status: &str) -> laravel::Result<Value> {
    let id = arg_u64(&arg, "percakapan_id")?;
    let mut p = Percakapan::find(id)
        .await?
        .ok_or_else(|| galat("percakapan tidak ditemukan"))?;
    update!(p { status_bot: status }).await?;
    Ok(json!({ "percakapan_id": p.id, "status_bot": status }))
}

pub async fn jeda_bot(arg: Value) -> laravel::Result<Value> {
    ubah_status_bot(arg, "jeda").await
}

pub async fn lanjutkan_bot(arg: Value) -> laravel::Result<Value> {
    ubah_status_bot(arg, "aktif").await
}

pub async fn tambah_bank(arg: Value) -> laravel::Result<Value> {
    let usaha_id = arg_u64(&arg, "usaha_id")?;
    let pemicu = arg_str(&arg, "pemicu").ok_or_else(|| galat("argumen pemicu wajib diisi"))?;
    let jawaban = arg_str(&arg, "jawaban").ok_or_else(|| galat("argumen jawaban wajib diisi"))?;
    if Usaha::find(usaha_id).await?.is_none() {
        return Err(galat("usaha tidak ditemukan"));
    }
    let b = create!(BankJawaban {
        usaha_id: usaha_id,
        pemicu: pemicu,
        jawaban: jawaban,
        kata_unit: arg_str(&arg, "kata_unit"),
        aktif: true,
        dibuat_pada: laravel::now(),
    })
    .await?;
    Ok(bank_json(&b))
}

pub async fn ubah_bank(arg: Value) -> laravel::Result<Value> {
    let id = arg_u64(&arg, "bank_id")?;
    let mut b = BankJawaban::find(id)
        .await?
        .ok_or_else(|| galat("bank jawaban tidak ditemukan"))?;
    if let Some(v) = arg_str(&arg, "pemicu") {
        update!(b { pemicu: v }).await?;
    }
    if let Some(v) = arg_str(&arg, "jawaban") {
        update!(b { jawaban: v }).await?;
    }
    if let Some(v) = arg.get("kata_unit").and_then(Value::as_str) {
        let nilai = v.trim();
        let nilai = if nilai.is_empty() { None } else { Some(nilai) };
        update!(b { kata_unit: nilai }).await?;
    }
    if let Some(aktif) = arg.get("aktif").and_then(Value::as_bool) {
        update!(b { aktif: aktif }).await?;
    }
    Ok(bank_json(&b))
}

pub async fn setujui_report(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let id = arg_u64(&arg, "report_id")?;
    // Jalur yang sama dengan panel: report::setujui_report -> kirim_ke_grup.
    let r = crate::report::setujui_report(id).await.map_err(|e| galat(&e))?;
    Ok(report_json(&r).await)
}

pub async fn tolak_report(arg: Value) -> laravel::Result<Value> {
    let id = arg_u64(&arg, "report_id")?;
    let r = crate::report::tolak_report(id).await.map_err(|e| galat(&e))?;
    Ok(report_json(&r).await)
}

pub async fn mulai_latihan(arg: Value) -> laravel::Result<Value> {
    let usaha_id = arg_u64(&arg, "usaha_id")?;
    let mode = arg_str(&arg, "mode").unwrap_or("latihan");
    if mode != "latihan" && mode != "ujian" {
        return Err(galat("mode harus latihan atau ujian"));
    }
    let jumlah = arg.get("jumlah_giliran").and_then(Value::as_i64).unwrap_or(5);
    if !(1..=10).contains(&jumlah) {
        return Err(galat("jumlah_giliran harus antara 1 dan 10"));
    }
    if Usaha::find(usaha_id).await?.is_none() {
        return Err(galat("usaha tidak ditemukan"));
    }
    let sesi = create!(SesiLatihan {
        usaha_id: usaha_id,
        mode: mode,
        topik: arg_str(&arg, "topik"),
        status: "berjalan",
        jumlah_giliran: jumlah,
        dibuat_pada: laravel::now(),
    })
    .await?;
    let _ = crate::latihan::JalankanLatihan { sesi_id: sesi.id }.dispatch().await;
    Ok(json!({
        "id": sesi.id, "usaha_id": sesi.usaha_id, "mode": sesi.mode,
        "topik": sesi.topik, "status": sesi.status,
        "jumlah_giliran": sesi.jumlah_giliran,
    }))
}
