//! Tool MCP cakupan CRUD penuh (perintah pemilik 2026-12-05): setiap
//! resource panel punya tool baca/tambah/ubah/hapus di sini, memanggil
//! model & layanan yang sama dengan API panel — tidak ada aturan ganda.
//! Semua tool ubah/hapus wajib `alasan` (ditegakkan handler MCP + di
//! dalam tool) dan tercatat di jejak_mcp. Hapus = DELETE permanen,
//! selaras panel; menonaktifkan lewat tool ubah { aktif: false }.

use laravel::model::{create, update};
use serde_json::{Value, json};

use super::ringkasan::samarkan_nomor;
use crate::mcp::{AlatDef, Tingkat};
use crate::models::{
    BankJawaban, DokumenPengetahuan, FUNGSI, FaktaSumberData, FungsiAi, Grup, GrupSinonim, KataKamus, ModeJalur,
    ModeUsaha, Nomor, OauthKlien, OauthToken, Pengaturan, Percakapan, Persona, PertanyaanTakTerjawab, PotonganDokumen,
    ProviderAi, ReportGrup, SesiLatihan, SumberData, TemplatePesan, TokenMcp, Usaha, UsulanBank, UsulanSinonim,
    UsulanSumberData, nomor_valid, samarkan,
};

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

fn arg_bool(arg: &Value, kunci: &str) -> Option<bool> {
    arg.get(kunci).and_then(Value::as_bool)
}

fn arg_arr(arg: &Value, kunci: &str) -> Option<Vec<String>> {
    arg.get(kunci)
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
}

fn wajib_alasan(arg: &Value) -> laravel::Result<()> {
    if arg_str(arg, "alasan").is_some() {
        Ok(())
    } else {
        Err(galat("argumen alasan wajib diisi untuk tool ini"))
    }
}

fn batas(arg: &Value) -> u64 {
    arg.get("batas").and_then(Value::as_u64).unwrap_or(20).clamp(1, 100)
}

async fn wajib_usaha(usaha_id: u64) -> laravel::Result<Usaha> {
    Usaha::find(usaha_id)
        .await?
        .ok_or_else(|| galat("usaha tidak ditemukan"))
}

fn usaha_json(u: &Usaha) -> Value {
    json!({
        "id": u.id, "nama": u.nama, "slug": u.slug, "aktif": u.aktif,
        "gaya_bahasa": u.gaya_bahasa,
    })
}

fn nomor_json(n: &Nomor) -> Value {
    json!({
        "id": n.id, "nomor": samarkan_nomor(&n.nomor), "jalur": n.jalur,
        "status": n.status, "usaha_id": n.usaha_id, "label": n.label,
        "auto_reply": n.auto_reply, "dipakai_sistem_lama": n.dipakai_sistem_lama,
        "aktif": n.aktif,
    })
}

/// nomor_json + tempelan multi-usaha dari pivot: `usaha` = daftar
/// {id, utama} (utama lebih dulu) dan `usaha_utama_id`. `usaha_id`
/// tetap usaha utama (cermin) demi kompatibilitas.
pub(super) async fn nomor_json_lengkap(n: &Nomor) -> Value {
    let mut v = nomor_json(n);
    let tempelan = n.daftar_usaha().await.unwrap_or_default();
    v["usaha"] = json!(
        tempelan
            .iter()
            .map(|t| json!({ "id": t.usaha_id, "utama": t.utama }))
            .collect::<Vec<_>>()
    );
    v["usaha_utama_id"] = json!(tempelan.iter().find(|t| t.utama).map(|t| t.usaha_id));
    v
}

fn bank_json(b: &BankJawaban) -> Value {
    json!({
        "id": b.id, "usaha_id": b.usaha_id, "pemicu": b.pemicu,
        "jawaban": b.jawaban, "kata_unit": b.kata_unit, "aktif": b.aktif,
    })
}

fn sumber_json(s: &SumberData) -> Value {
    json!({
        "id": s.id, "usaha_id": s.usaha_id, "nama": s.nama, "jenis": s.jenis,
        "url": s.url, "token": s.token.as_deref().map(|t| samarkan(t)), "aktif": s.aktif,
    })
}

fn fakta_json(f: &FaktaSumberData) -> Value {
    json!({
        "id": f.id, "usaha_id": f.usaha_id, "sumber_data_id": f.sumber_data_id,
        "kunci": f.kunci, "label": f.label, "nilai": f.nilai,
        "dokumen_id": f.dokumen_id, "kutipan_sumber": f.kutipan_sumber,
        "perlu_ditinjau": f.perlu_ditinjau, "aktif": f.aktif,
    })
}

fn template_json(t: &TemplatePesan) -> Value {
    json!({
        "id": t.id, "usaha_id": t.usaha_id, "nama": t.nama, "bahasa": t.bahasa,
        "isi": t.isi, "aktif": t.aktif,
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

// ---------------- Usaha ----------------

pub async fn baca_usaha(arg: Value) -> laravel::Result<Value> {
    let u = wajib_usaha(arg_u64(&arg, "usaha_id")?).await?;
    Ok(usaha_json(&u))
}

pub async fn tambah_usaha(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let nama = arg_str(&arg, "nama").ok_or_else(|| galat("argumen nama wajib diisi"))?;
    if Pengaturan::ambil().await?.mode_usaha == ModeUsaha::Satu {
        return Err(galat("Mode satu usaha: hanya ada usaha Utama"));
    }
    let slug = Usaha::slug_unik(nama).await?;
    let u = create!(Usaha {
        nama: nama,
        slug: slug.as_str(),
        dibuat_pada: laravel::now(),
    })
    .await?;
    Ok(usaha_json(&u))
}

pub async fn ubah_usaha(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let mut u = wajib_usaha(arg_u64(&arg, "usaha_id")?).await?;
    if let Some(nama) = arg_str(&arg, "nama") {
        // Slug dipertahankan bila nama baru setara slug lama (pola panel).
        let slug = if crate::models::usaha::buat_slug(nama) == u.slug {
            u.slug.clone()
        } else {
            Usaha::slug_unik(nama).await?
        };
        update!(u {
            nama: nama,
            slug: slug.as_str()
        })
        .await?;
    }
    if let Some(aktif) = arg_bool(&arg, "aktif") {
        update!(u { aktif: aktif }).await?;
    }
    if let Some(gaya) = arg.get("gaya_bahasa") {
        let nilai = gaya.as_str().map(str::trim).filter(|s| !s.is_empty());
        update!(u { gaya_bahasa: nilai }).await?;
    }
    Ok(usaha_json(&u))
}

pub async fn hapus_usaha(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let u = wajib_usaha(arg_u64(&arg, "usaha_id")?).await?;
    if u.slug == "utama" && Pengaturan::ambil().await?.mode_usaha == ModeUsaha::Satu {
        return Err(galat("Usaha Utama tidak bisa dihapus pada mode satu usaha"));
    }
    let id = u.id;
    u.delete().await?;
    Ok(json!({ "terhapus": true, "usaha_id": id }))
}

// ---------------- Persona ----------------

fn persona_json(p: &Persona) -> Value {
    json!({
        "id": p.id, "usaha_id": p.usaha_id, "nama": p.nama,
        "karakter": p.karakter, "gaya_bahasa": p.gaya_bahasa,
        "instruksi_wajib": p.instruksi_wajib, "larangan": p.larangan,
    })
}

pub async fn ambil_persona(arg: Value) -> laravel::Result<Value> {
    let usaha_id = arg_u64(&arg, "usaha_id")?;
    wajib_usaha(usaha_id).await?;
    let p = Persona::untuk_usaha(usaha_id).await?;
    Ok(json!({ "persona": p.as_ref().map(persona_json) }))
}

/// Buat persona baru (nama wajib) atau ubah kolom yang diberikan pada
/// persona yang sudah ada. Satu persona per usaha — sama seperti panel.
pub async fn ubah_persona(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let usaha_id = arg_u64(&arg, "usaha_id")?;
    wajib_usaha(usaha_id).await?;
    match Persona::untuk_usaha(usaha_id).await? {
        Some(mut p) => {
            if let Some(nama) = arg_str(&arg, "nama") {
                update!(p { nama: nama }).await?;
            }
            if let Some(v) = arg.get("karakter") {
                let nilai = v.as_str().map(str::trim).unwrap_or("");
                update!(p { karakter: nilai }).await?;
            }
            if let Some(v) = arg.get("gaya_bahasa") {
                let nilai = v.as_str().map(str::trim).unwrap_or("");
                update!(p { gaya_bahasa: nilai }).await?;
            }
            if let Some(v) = arg.get("instruksi_wajib") {
                let nilai = v.as_str().map(str::trim).filter(|s| !s.is_empty());
                update!(p { instruksi_wajib: nilai }).await?;
            }
            if let Some(v) = arg.get("larangan") {
                let nilai = v.as_str().map(str::trim).filter(|s| !s.is_empty());
                update!(p { larangan: nilai }).await?;
            }
            Ok(persona_json(&p))
        }
        None => {
            let nama =
                arg_str(&arg, "nama").ok_or_else(|| galat("argumen nama wajib diisi untuk membuat persona baru"))?;
            let p = create!(Persona {
                usaha_id: usaha_id,
                nama: nama,
                karakter: arg_str(&arg, "karakter").unwrap_or(""),
                gaya_bahasa: arg_str(&arg, "gaya_bahasa").unwrap_or(""),
                instruksi_wajib: arg_str(&arg, "instruksi_wajib"),
                larangan: arg_str(&arg, "larangan")
            })
            .await?;
            Ok(persona_json(&p))
        }
    }
}

// ---------------- Nomor ----------------

pub async fn baca_nomor(arg: Value) -> laravel::Result<Value> {
    let id = arg_u64(&arg, "nomor_id")?;
    let n = Nomor::find(id).await?.ok_or_else(|| galat("nomor tidak ditemukan"))?;
    Ok(nomor_json_lengkap(&n).await)
}

pub async fn tambah_nomor(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let mentah = arg_str(&arg, "nomor").ok_or_else(|| galat("argumen nomor wajib diisi"))?;
    let nomor: String = mentah.chars().filter(|c| c.is_ascii_digit()).collect();
    if !nomor_valid(&nomor) {
        return Err(galat("Format nomor tidak valid (awali 62, 8–13 digit setelahnya)"));
    }
    if Pengaturan::ambil().await?.mode_jalur == ModeJalur::Cloud {
        return Err(galat("Mode jalur Cloud API saja — gateway Baileys tidak aktif"));
    }
    // Lookup per-jalur, sama seperti handler panel: baris official untuk
    // nomor yang sama tidak menghalangi penautan unofficial.
    let ada = Nomor::cari(&nomor, "unofficial").await?;
    let mut n = match ada {
        Some(n) => {
            if n.status == "connected" || n.status == "terhubung" {
                return Err(galat("Nomor sudah terhubung"));
            }
            n
        }
        None => {
            create!(Nomor {
                nomor: nomor.as_str(),
                jalur: "unofficial",
                status: "belum-terhubung",
                dibuat_pada: laravel::now(),
            })
            .await?
        }
    };
    match crate::gateway::KlienGateway::baru().mulai(&nomor, false).await {
        Ok(s) => {
            if !s.status.is_empty() {
                let st = s.status.clone();
                let _ = update!(n {
                    status: st.as_str(),
                    status_pada: Some(laravel::now())
                })
                .await;
            }
            Ok(json!({
                "nomor": samarkan_nomor(&nomor),
                "status": if s.status.is_empty() { n.status.clone() } else { s.status },
                "qr": s.qr,
                "pairing_code": s.pairing_code,
            }))
        }
        Err(e) => Err(galat(&pesan_gateway(e))),
    }
}

fn pesan_gateway(e: crate::gateway::GalatGateway) -> String {
    match e {
        crate::gateway::GalatGateway::TakTerjangkau => "Gateway tidak bisa dihubungi".to_owned(),
        crate::gateway::GalatGateway::Ditolak(p) => p,
        crate::gateway::GalatGateway::Lain(p) => p,
    }
}

pub async fn ubah_nomor(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let id = arg_u64(&arg, "nomor_id")?;
    let mut n = Nomor::find(id).await?.ok_or_else(|| galat("nomor tidak ditemukan"))?;
    // Tempelan multi-usaha: `usaha_ids` (array) menggantikan himpunan
    // lama; `usaha_utama_id` menandai yang utama (wajib anggota
    // himpunan). Parameter tunggal lama `usaha_id` tetap diterima =
    // himpunan satu anggota sekaligus utama.
    if let Some(arr) = arg.get("usaha_ids") {
        let Some(items) = arr.as_array() else {
            return Err(galat("argumen usaha_ids harus berupa array angka"));
        };
        let mut ids: Vec<u64> = Vec::new();
        for it in items {
            let Some(uid) = it.as_u64() else {
                return Err(galat("argumen usaha_ids harus berupa array angka"));
            };
            wajib_usaha(uid).await?;
            if !ids.contains(&uid) {
                ids.push(uid);
            }
        }
        let utama = arg.get("usaha_utama_id").and_then(Value::as_u64);
        if let Some(u) = utama {
            if !ids.contains(&u) {
                return Err(galat("usaha_utama_id harus termasuk usaha_ids"));
            }
        }
        n.tetapkan_usaha(&ids, utama).await?;
    } else if let Some(uid) = arg.get("usaha_id").and_then(Value::as_u64) {
        wajib_usaha(uid).await?;
        n.tetapkan_usaha(&[uid], Some(uid)).await?;
    }
    if let Some(label) = arg.get("label") {
        let nilai = label.as_str().map(str::trim).filter(|s| !s.is_empty());
        update!(n { label: nilai }).await?;
    }
    if let Some(v) = arg_bool(&arg, "dipakai_sistem_lama") {
        update!(n { dipakai_sistem_lama: v }).await?;
    }
    if let Some(v) = arg_bool(&arg, "auto_reply") {
        if v && n.dipakai_sistem_lama {
            return Err(galat(
                "Nomor masih dipakai sistem lama — auto-reply tidak boleh dinyalakan",
            ));
        }
        update!(n { auto_reply: v }).await?;
    }
    if let Some(v) = arg_bool(&arg, "aktif") {
        update!(n { aktif: v }).await?;
    }
    Ok(nomor_json_lengkap(&n).await)
}

pub async fn putus_nomor(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let id = arg_u64(&arg, "nomor_id")?;
    let mut n = Nomor::find(id).await?.ok_or_else(|| galat("nomor tidak ditemukan"))?;
    if n.jalur != "unofficial" {
        return Err(galat(
            "Nomor official tidak diputuskan dari sini — kelola koneksi Kirim-nya di panel",
        ));
    }
    // Best-effort, sama seperti panel: kegagalan menghentikan sesi di
    // gateway (sesi mati/timeout) tidak memveto hasil lokal; dicatat
    // sebagai peringatan di Log Error. Kredensial di gateway
    // DIPERTAHANKAN — nomor bisa ditautkan ulang tanpa QR.
    if let Err(e) = crate::gateway::KlienGateway::baru().putus(&n.nomor).await {
        crate::log_error::catat(
            crate::log_error::PERINGATAN,
            crate::log_error::GATEWAY,
            &format!(
                "Panggilan sesi gateway gagal saat putus_nomor MCP {} — hasil lokal tetap dijalankan: {}",
                n.nomor,
                pesan_gateway(e)
            ),
            Some(json!({ "nomor": n.nomor, "aksi": "putus_nomor_mcp" })),
            n.usaha_id,
            Some(n.id),
        )
        .await;
    }
    update!(n {
        status: "terputus",
        status_pada: Some(laravel::now())
    })
    .await?;
    Ok(json!({ "terputus": true, "nomor_id": id }))
}

pub async fn hapus_nomor(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let id = arg_u64(&arg, "nomor_id")?;
    let n = Nomor::find(id).await?.ok_or_else(|| galat("nomor tidak ditemukan"))?;
    if n.jalur != "unofficial" {
        return Err(galat(
            "Nomor official tidak dihapus dari sini — hapus koneksi Kirim-nya di panel",
        ));
    }
    // Best-effort, sama seperti panel: kegagalan membersihkan sesi di
    // gateway (sesi mati/timeout) tidak memveto hasil lokal; dicatat
    // sebagai peringatan di Log Error.
    if let Err(e) = crate::gateway::KlienGateway::baru().hapus(&n.nomor).await {
        crate::log_error::catat(
            crate::log_error::PERINGATAN,
            crate::log_error::GATEWAY,
            &format!(
                "Pembersihan sesi gateway gagal saat hapus_nomor MCP {} — hasil lokal tetap dijalankan: {}",
                n.nomor,
                pesan_gateway(e)
            ),
            Some(json!({ "nomor": n.nomor, "aksi": "hapus_nomor_mcp" })),
            n.usaha_id,
            Some(n.id),
        )
        .await;
    }
    // Pola panel: nomor yang punya riwayat percakapan hanya ditandai
    // terputus; baris dihapus bila belum ada percakapan.
    let punya = Percakapan::query()
        .filter(Percakapan::nomor_id.eq(n.id))
        .count()
        .await
        .unwrap_or(0)
        > 0;
    if punya {
        let mut n = n;
        update!(n {
            status: "terputus",
            status_pada: Some(laravel::now())
        })
        .await?;
        Ok(json!({ "terhapus": false, "ditandai_terputus": true, "nomor_id": id }))
    } else {
        n.delete().await?;
        Ok(json!({ "terhapus": true, "nomor_id": id }))
    }
}

// ---------------- Provider AI ----------------

fn provider_json(p: &ProviderAi) -> Value {
    // Bentuk yang sama dengan panel — rahasia selalu tersamar.
    crate::http::handlers::provider_ai::ringkasan(p)
}

pub async fn daftar_provider(arg: Value) -> laravel::Result<Value> {
    let semua = ProviderAi::query()
        .order_by(ProviderAi::id.asc())
        .limit(batas(&arg))
        .get()
        .await?;
    Ok(json!({ "provider": semua.iter().map(provider_json).collect::<Vec<_>>() }))
}

pub async fn baca_provider(arg: Value) -> laravel::Result<Value> {
    let id = arg_u64(&arg, "provider_id")?;
    let p = ProviderAi::find(id)
        .await?
        .ok_or_else(|| galat("provider AI tidak ditemukan"))?;
    Ok(provider_json(&p))
}

pub async fn tambah_provider(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let nama = arg_str(&arg, "nama").ok_or_else(|| galat("argumen nama wajib diisi"))?;
    let metode = arg_str(&arg, "metode_auth").unwrap_or("api_key");
    if metode != "api_key" && metode != "oauth" {
        return Err(galat("metode_auth harus api_key atau oauth"));
    }
    let preset = arg_str(&arg, "jenis_preset");
    if let Some(p) = preset {
        if !["claude", "codex", "antigravity", "grok", "custom"].contains(&p) {
            return Err(galat("jenis_preset tidak dikenal"));
        }
    }
    if metode == "oauth" {
        let Some(p) = preset else {
            return Err(galat("Provider oauth wajib memilih jenis_preset"));
        };
        if !crate::ai::PRESET_OAUTH.contains(&p) {
            return Err(galat("jenis_preset oauth harus claude, codex, antigravity, atau grok"));
        }
    }
    let p = create!(ProviderAi {
        nama: nama,
        metode_auth: metode,
        jenis_preset: preset,
        base_url: arg_str(&arg, "base_url"),
        api_key: arg_str(&arg, "api_key"),
        status_koneksi: "belum",
        aktif: arg_bool(&arg, "aktif").unwrap_or(true),
        dibuat_pada: laravel::now(),
    })
    .await?;
    Ok(provider_json(&p))
}

pub async fn ubah_provider(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let id = arg_u64(&arg, "provider_id")?;
    let mut p = ProviderAi::find(id)
        .await?
        .ok_or_else(|| galat("provider AI tidak ditemukan"))?;
    if let Some(nama) = arg_str(&arg, "nama") {
        update!(p { nama: nama }).await?;
    }
    if let Some(metode) = arg_str(&arg, "metode_auth") {
        if metode != "api_key" && metode != "oauth" {
            return Err(galat("metode_auth harus api_key atau oauth"));
        }
        update!(p { metode_auth: metode }).await?;
    }
    if let Some(preset) = arg_str(&arg, "jenis_preset") {
        update!(p {
            jenis_preset: Some(preset)
        })
        .await?;
    }
    if let Some(base) = arg.get("base_url") {
        let nilai = base.as_str().map(str::trim).filter(|s| !s.is_empty());
        update!(p { base_url: nilai }).await?;
    }
    if let Some(kunci) = arg_str(&arg, "api_key") {
        update!(p { api_key: Some(kunci) }).await?;
    }
    if let Some(aktif) = arg_bool(&arg, "aktif") {
        update!(p { aktif: aktif }).await?;
    }
    Ok(provider_json(&p))
}

pub async fn hapus_provider(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let id = arg_u64(&arg, "provider_id")?;
    let p = ProviderAi::find(id)
        .await?
        .ok_or_else(|| galat("provider AI tidak ditemukan"))?;
    p.delete().await?;
    Ok(json!({ "terhapus": true, "provider_id": id }))
}

pub async fn deteksi_model_provider(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let id = arg_u64(&arg, "provider_id")?;
    let mut p = ProviderAi::find(id)
        .await?
        .ok_or_else(|| galat("provider AI tidak ditemukan"))?;
    let (model, sumber) = if p.oauth() {
        crate::ai::pemanggil::deteksi_model_oauth(&mut p)
            .await
            .map_err(|e| galat(&e.pesan))?
    } else {
        match crate::ai::pemanggil::deteksi_model_api_key(&p).await {
            Ok(m) => (m, "live"),
            Err(e) => {
                crate::ai::tandai_status(p.id, "gagal").await;
                return Err(galat(&e.pesan));
            }
        }
    };
    crate::ai::tandai_status(p.id, "terhubung").await;
    // Simpan hasil deteksi di baris provider (pola handler panel) agar
    // daftar model tidak hilang saat halaman dimuat ulang.
    let daftar = serde_json::to_string(&model).unwrap_or_else(|_| "[]".to_owned());
    let mut salinan = p.clone();
    let _ = update!(salinan {
        daftar_model: Some(daftar.as_str()),
        sumber_model: Some(sumber),
        model_dideteksi_pada: Some(laravel::now()),
    })
    .await;
    Ok(json!({ "terhubung": true, "model": model, "sumber": sumber }))
}

// ---------------- Fungsi AI ----------------

pub async fn daftar_fungsi_ai(_arg: Value) -> laravel::Result<Value> {
    // MCP = superadmin platform: memetakan usaha Utama (pemilik).
    let utama = crate::models::Usaha::utama().await?.id;
    let semua: Vec<_> = FungsiAi::query()
        .get()
        .await?
        .into_iter()
        .filter(|b| b.usaha_id == Some(utama))
        .collect();
    let items: Vec<Value> = FUNGSI
        .iter()
        .map(|f| {
            let baris = semua.iter().find(|b| &b.fungsi == f);
            json!({
                "fungsi": f,
                "provider_ai_id": baris.and_then(|b| b.provider_ai_id),
                "model": baris.and_then(|b| b.model.clone()),
            })
        })
        .collect();
    Ok(json!({ "fungsi_ai": items }))
}

pub async fn ubah_fungsi_ai(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let fungsi = arg_str(&arg, "fungsi").ok_or_else(|| galat("argumen fungsi wajib diisi"))?;
    if !FUNGSI.contains(&fungsi) {
        return Err(galat(
            "fungsi harus salah satu dari: balas, siswa, juri, report, sinonim, ekstrak",
        ));
    }
    let provider_id = arg.get("provider_ai_id").and_then(Value::as_u64);
    if let Some(pid) = provider_id {
        if ProviderAi::find(pid).await?.is_none() {
            return Err(galat("provider_ai_id tidak ditemukan"));
        }
    }
    let model = arg_str(&arg, "model");
    let utama = crate::models::Usaha::utama().await?.id;
    let ada = FungsiAi::query()
        .filter(FungsiAi::fungsi.eq(fungsi))
        .get()
        .await?
        .into_iter()
        .find(|b| b.usaha_id == Some(utama));
    match ada {
        Some(mut b) => {
            update!(b {
                provider_ai_id: provider_id,
                model: model,
            })
            .await?;
        }
        None => {
            create!(FungsiAi {
                fungsi: fungsi,
                usaha_id: Some(utama),
                provider_ai_id: provider_id,
                model: model,
                dibuat_pada: laravel::now(),
            })
            .await?;
        }
    }
    Ok(json!({ "fungsi": fungsi, "provider_ai_id": provider_id, "model": model }))
}

// ---------------- Bank jawaban (daftar + hapus; cari/tambah/ubah sudah ada) ----------------

pub async fn daftar_bank(arg: Value) -> laravel::Result<Value> {
    let mut q = BankJawaban::query();
    if let Some(uid) = arg.get("usaha_id").and_then(Value::as_u64) {
        q = q.filter(BankJawaban::usaha_id.eq(uid));
    }
    let semua = q.order_by(BankJawaban::id.asc()).limit(batas(&arg)).get().await?;
    Ok(json!({ "bank": semua.iter().map(bank_json).collect::<Vec<_>>() }))
}

pub async fn hapus_bank(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let id = arg_u64(&arg, "bank_id")?;
    let b = BankJawaban::find(id)
        .await?
        .ok_or_else(|| galat("bank jawaban tidak ditemukan"))?;
    b.delete().await?;
    Ok(json!({ "terhapus": true, "bank_id": id }))
}

// ---------------- Sumber data ----------------

pub async fn daftar_sumber(arg: Value) -> laravel::Result<Value> {
    let mut q = SumberData::query();
    if let Some(uid) = arg.get("usaha_id").and_then(Value::as_u64) {
        q = q.filter(SumberData::usaha_id.eq(uid));
    }
    let semua = q.order_by(SumberData::id.asc()).limit(batas(&arg)).get().await?;
    Ok(json!({ "sumber": semua.iter().map(sumber_json).collect::<Vec<_>>() }))
}

pub async fn baca_sumber(arg: Value) -> laravel::Result<Value> {
    let id = arg_u64(&arg, "sumber_id")?;
    let s = SumberData::find(id)
        .await?
        .ok_or_else(|| galat("sumber data tidak ditemukan"))?;
    Ok(sumber_json(&s))
}

pub async fn tambah_sumber(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let usaha_id = arg_u64(&arg, "usaha_id")?;
    wajib_usaha(usaha_id).await?;
    let nama = arg_str(&arg, "nama").ok_or_else(|| galat("argumen nama wajib diisi"))?;
    let url = arg_str(&arg, "url").ok_or_else(|| galat("argumen url wajib diisi"))?;
    let jenis = arg_str(&arg, "jenis").unwrap_or("http");
    if jenis != "mcp" && jenis != "http" {
        return Err(galat("jenis harus mcp atau http"));
    }
    let s = create!(SumberData {
        usaha_id: usaha_id,
        nama: nama,
        jenis: jenis,
        url: url,
        token: arg_str(&arg, "token"),
        aktif: arg_bool(&arg, "aktif").unwrap_or(true),
        dibuat_pada: laravel::now(),
    })
    .await?;
    Ok(sumber_json(&s))
}

pub async fn ubah_sumber(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let id = arg_u64(&arg, "sumber_id")?;
    let mut s = SumberData::find(id)
        .await?
        .ok_or_else(|| galat("sumber data tidak ditemukan"))?;
    if let Some(v) = arg_str(&arg, "nama") {
        update!(s { nama: v }).await?;
    }
    if let Some(v) = arg_str(&arg, "jenis") {
        if v != "mcp" && v != "http" {
            return Err(galat("jenis harus mcp atau http"));
        }
        update!(s { jenis: v }).await?;
    }
    if let Some(v) = arg_str(&arg, "url") {
        update!(s { url: v }).await?;
    }
    if let Some(v) = arg_str(&arg, "token") {
        update!(s { token: Some(v) }).await?;
    }
    if let Some(aktif) = arg_bool(&arg, "aktif") {
        update!(s { aktif: aktif }).await?;
    }
    Ok(sumber_json(&s))
}

pub async fn hapus_sumber(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let id = arg_u64(&arg, "sumber_id")?;
    let s = SumberData::find(id)
        .await?
        .ok_or_else(|| galat("sumber data tidak ditemukan"))?;
    if s.jenis == "dokumen" {
        return Err(galat(
            "Sumber internal \"Fakta dari Dokumen\" tidak bisa dihapus — hapus faktanya satu per satu",
        ));
    }
    s.delete().await?;
    Ok(json!({ "terhapus": true, "sumber_id": id }))
}

// ---------------- Fakta sumber data ----------------

pub async fn daftar_fakta(arg: Value) -> laravel::Result<Value> {
    let mut q = FaktaSumberData::query();
    if let Some(uid) = arg.get("usaha_id").and_then(Value::as_u64) {
        q = q.filter(FaktaSumberData::usaha_id.eq(uid));
    }
    let semua = q.order_by(FaktaSumberData::id.asc()).limit(batas(&arg)).get().await?;
    Ok(json!({ "fakta": semua.iter().map(fakta_json).collect::<Vec<_>>() }))
}

pub async fn ubah_fakta(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let id = arg_u64(&arg, "fakta_id")?;
    let mut f = FaktaSumberData::find(id)
        .await?
        .ok_or_else(|| galat("fakta tidak ditemukan"))?;
    if let Some(v) = arg_str(&arg, "nilai") {
        update!(f { nilai: v }).await?;
    }
    if let Some(v) = arg_str(&arg, "label") {
        update!(f { label: v }).await?;
    }
    if let Some(aktif) = arg_bool(&arg, "aktif") {
        update!(f { aktif: aktif }).await?;
    }
    if let Some(v) = arg_bool(&arg, "perlu_ditinjau") {
        update!(f { perlu_ditinjau: v }).await?;
    }
    Ok(fakta_json(&f))
}

pub async fn hapus_fakta(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let id = arg_u64(&arg, "fakta_id")?;
    let f = FaktaSumberData::find(id)
        .await?
        .ok_or_else(|| galat("fakta tidak ditemukan"))?;
    f.delete().await?;
    Ok(json!({ "terhapus": true, "fakta_id": id }))
}

// ---------------- Usulan sumber data (hasil ekstrak dokumen) ----------------

fn usulan_sumber_json(u: &UsulanSumberData) -> Value {
    json!({
        "id": u.id, "usaha_id": u.usaha_id, "dokumen_id": u.dokumen_id,
        "kunci": u.kunci, "label": u.label, "nilai": u.nilai,
        "kutipan_sumber": u.kutipan_sumber, "kutipan_valid": u.kutipan_valid,
        "fokus": u.fokus, "status": u.status,
    })
}

pub async fn daftar_usulan_sumber(arg: Value) -> laravel::Result<Value> {
    let mut q = UsulanSumberData::query();
    if let Some(uid) = arg.get("usaha_id").and_then(Value::as_u64) {
        q = q.filter(UsulanSumberData::usaha_id.eq(uid));
    }
    if let Some(st) = arg_str(&arg, "status") {
        q = q.filter(UsulanSumberData::status.eq(st.to_owned()));
    }
    let semua = q.order_by(UsulanSumberData::id.desc()).limit(batas(&arg)).get().await?;
    Ok(json!({ "usulan": semua.iter().map(usulan_sumber_json).collect::<Vec<_>>() }))
}

pub async fn setujui_usulan_sumber(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let id = arg_u64(&arg, "usulan_id")?;
    let mut u = UsulanSumberData::find(id)
        .await?
        .ok_or_else(|| galat("usulan sumber data tidak ditemukan"))?;
    if u.status != "menunggu" {
        return Err(galat("Usulan yang sudah diputuskan tidak bisa disetujui lagi"));
    }
    let ada = FaktaSumberData::query()
        .filter(FaktaSumberData::usaha_id.eq(u.usaha_id) & FaktaSumberData::kunci.eq(u.kunci.as_str()))
        .first()
        .await?;
    let sumber = crate::sumber::ekstrak::sumber_internal(u.usaha_id)
        .await
        .map_err(|e| galat(&format!("Sumber internal tidak bisa disiapkan: {e}")))?;
    let fakta = match ada {
        None => {
            create!(FaktaSumberData {
                usaha_id: u.usaha_id,
                sumber_data_id: sumber.id,
                kunci: u.kunci.as_str(),
                label: u.label.as_str(),
                nilai: u.nilai.as_str(),
                dokumen_id: Some(u.dokumen_id),
                potongan_id: u.potongan_id,
                kutipan_sumber: Some(u.kutipan_sumber.as_str()),
                perlu_ditinjau: false,
                aktif: true,
                dibuat_pada: laravel::now(),
            })
            .await?
        }
        Some(mut lama) => match arg_str(&arg, "konflik") {
            Some("ganti") => {
                update!(lama {
                    label: u.label.as_str(),
                    nilai: u.nilai.as_str(),
                    dokumen_id: Some(u.dokumen_id),
                    potongan_id: u.potongan_id,
                    kutipan_sumber: Some(u.kutipan_sumber.as_str()),
                    perlu_ditinjau: false,
                })
                .await?;
                lama
            }
            Some("nama_baru") => {
                let kunci_baru = arg_str(&arg, "kunci_baru")
                    .map(crate::sumber::ekstrak::slug_kunci)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| galat("kunci_baru wajib diisi untuk konflik nama_baru"))?;
                let tabrakan = FaktaSumberData::query()
                    .filter(FaktaSumberData::usaha_id.eq(u.usaha_id) & FaktaSumberData::kunci.eq(kunci_baru.as_str()))
                    .count()
                    .await
                    .unwrap_or(0);
                if tabrakan > 0 {
                    return Err(galat(&format!("Kunci \"{kunci_baru}\" juga sudah dipakai")));
                }
                create!(FaktaSumberData {
                    usaha_id: u.usaha_id,
                    sumber_data_id: sumber.id,
                    kunci: kunci_baru.as_str(),
                    label: u.label.as_str(),
                    nilai: u.nilai.as_str(),
                    dokumen_id: Some(u.dokumen_id),
                    potongan_id: u.potongan_id,
                    kutipan_sumber: Some(u.kutipan_sumber.as_str()),
                    perlu_ditinjau: false,
                    aktif: true,
                    dibuat_pada: laravel::now(),
                })
                .await?
            }
            _ => {
                return Err(galat(&format!(
                    "Kunci \"{}\" sudah dipakai fakta lain (nilai saat ini: \"{}\"). Sertakan konflik=\"ganti\" atau konflik=\"nama_baru\" + kunci_baru.",
                    lama.kunci, lama.nilai
                )));
            }
        },
    };
    update!(u {
        status: "disetujui",
        diputuskan_pada: Some(laravel::now()),
    })
    .await?;
    Ok(fakta_json(&fakta))
}

pub async fn tolak_usulan_sumber(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let id = arg_u64(&arg, "usulan_id")?;
    let mut u = UsulanSumberData::find(id)
        .await?
        .ok_or_else(|| galat("usulan sumber data tidak ditemukan"))?;
    if u.status != "menunggu" {
        return Err(galat("Usulan yang sudah diputuskan tidak bisa ditolak lagi"));
    }
    update!(u {
        status: "ditolak",
        diputuskan_pada: Some(laravel::now()),
    })
    .await?;
    Ok(usulan_sumber_json(&u))
}

// ---------------- Dokumen pengetahuan ----------------

fn dokumen_json(d: &DokumenPengetahuan) -> Value {
    crate::http::handlers::dokumen::ringkasan(d)
}

pub async fn daftar_dokumen(arg: Value) -> laravel::Result<Value> {
    let mut q = DokumenPengetahuan::query();
    if let Some(uid) = arg.get("usaha_id").and_then(Value::as_u64) {
        q = q.filter(DokumenPengetahuan::usaha_id.eq(uid));
    }
    let semua = q
        .order_by(DokumenPengetahuan::id.desc())
        .limit(batas(&arg))
        .get()
        .await?;
    Ok(json!({ "dokumen": semua.iter().map(dokumen_json).collect::<Vec<_>>() }))
}

pub async fn baca_dokumen(arg: Value) -> laravel::Result<Value> {
    let id = arg_u64(&arg, "dokumen_id")?;
    let d = DokumenPengetahuan::find(id)
        .await?
        .ok_or_else(|| galat("dokumen tidak ditemukan"))?;
    let potongan = PotonganDokumen::query()
        .filter(PotonganDokumen::dokumen_id.eq(id))
        .order_by(PotonganDokumen::urutan.asc())
        .limit(20)
        .get()
        .await?;
    let mut data = dokumen_json(&d);
    data["potongan"] = json!(
        potongan
            .iter()
            .map(|p| json!({ "urutan": p.urutan, "judul_seksi": p.judul_seksi, "isi": p.isi }))
            .collect::<Vec<_>>()
    );
    Ok(data)
}

pub async fn ubah_dokumen(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let id = arg_u64(&arg, "dokumen_id")?;
    let mut d = DokumenPengetahuan::find(id)
        .await?
        .ok_or_else(|| galat("dokumen tidak ditemukan"))?;
    if let Some(v) = arg_str(&arg, "nama") {
        update!(d { nama: v }).await?;
    }
    if let Some(aktif) = arg_bool(&arg, "aktif") {
        update!(d { aktif: aktif }).await?;
    }
    Ok(dokumen_json(&d))
}

pub async fn proses_ulang_dokumen(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let id = arg_u64(&arg, "dokumen_id")?;
    let mut d = DokumenPengetahuan::find(id)
        .await?
        .ok_or_else(|| galat("dokumen tidak ditemukan"))?;
    update!(d {
        status: "antre",
        alasan_gagal: None::<&str>,
    })
    .await?;
    let _ = crate::pengetahuan::proses::ProsesDokumen { dokumen_id: id }
        .dispatch()
        .await;
    let segar = DokumenPengetahuan::find(id).await?.unwrap_or(d);
    Ok(dokumen_json(&segar))
}

pub async fn ekstrak_sumber_dokumen(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let id = arg_u64(&arg, "dokumen_id")?;
    let jumlah = crate::sumber::ekstrak::ekstrak_dokumen(id, arg_str(&arg, "fokus"))
        .await
        .map_err(|e| galat(&e))?;
    Ok(json!({ "dokumen_id": id, "usulan_dibuat": jumlah }))
}

// ---------------- Sinonim ----------------

fn bersihkan_kata(daftar: &[String]) -> Vec<String> {
    let mut hasil: Vec<String> = Vec::new();
    for k in daftar {
        let k = k.trim().to_lowercase();
        if !k.is_empty() && !hasil.contains(&k) {
            hasil.push(k);
        }
    }
    hasil
}

fn kata_json(daftar: &[String]) -> String {
    serde_json::to_string(daftar).unwrap_or_else(|_| "[]".to_owned())
}

fn grup_sinonim_json(g: &GrupSinonim) -> Value {
    crate::http::handlers::sinonim::ringkasan_grup(g)
}

async fn ambil_grup_milik(id: u64) -> laravel::Result<GrupSinonim> {
    let g = GrupSinonim::find(id)
        .await?
        .ok_or_else(|| galat("grup sinonim tidak ditemukan"))?;
    if g.usaha_id.is_none() {
        return Err(galat("Kamus dasar terkunci dan tidak bisa diubah"));
    }
    Ok(g)
}

pub async fn ubah_sinonim(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let id = arg_u64(&arg, "grup_id")?;
    let mut g = ambil_grup_milik(id).await?;
    let usaha_id = g.usaha_id.unwrap_or(0);
    if let Some(v) = arg_str(&arg, "label") {
        update!(g { label: v }).await?;
    }
    if let Some(daftar) = arg_arr(&arg, "kata") {
        let kata = bersihkan_kata(&daftar);
        if kata.len() < 2 {
            return Err(galat("Grup sinonim butuh minimal 2 kata/frasa setara"));
        }
        let kata_s = kata_json(&kata);
        update!(g { kata: kata_s.as_str() }).await?;
    }
    if let Some(daftar) = arg_arr(&arg, "varian_typo") {
        let varian = bersihkan_kata(&daftar);
        let nilai = if varian.is_empty() {
            None
        } else {
            Some(kata_json(&varian))
        };
        update!(g {
            varian_typo: nilai.as_deref()
        })
        .await?;
    }
    if let Some(aktif) = arg_bool(&arg, "aktif") {
        update!(g { aktif: aktif }).await?;
    }
    let _ = crate::pengetahuan::tambang::segarkan_status_grup(usaha_id).await;
    Ok(grup_sinonim_json(&g))
}

pub async fn hapus_sinonim(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let id = arg_u64(&arg, "grup_id")?;
    let g = ambil_grup_milik(id).await?;
    let usaha_id = g.usaha_id.unwrap_or(0);
    g.delete().await?;
    let _ = crate::pengetahuan::tambang::segarkan_status_grup(usaha_id).await;
    Ok(json!({ "terhapus": true, "grup_id": id }))
}

pub async fn cari_sinonim(arg: Value) -> laravel::Result<Value> {
    let usaha_id = arg_u64(&arg, "usaha_id")?;
    wajib_usaha(usaha_id).await?;
    let kata = arg_str(&arg, "kata").ok_or_else(|| galat("argumen kata wajib diisi"))?;
    let mut hasil: Vec<Value> = crate::pengetahuan::kandidat_lokal(usaha_id, kata)
        .await
        .iter()
        .map(|k| json!({ "kata": k.kata, "sumber": k.sumber }))
        .collect();
    if arg_bool(&arg, "pakai_ai") == Some(true) {
        match crate::pengetahuan::kandidat_ai(usaha_id, kata).await {
            Ok(daftar) => {
                for k in daftar {
                    let entri = json!({ "kata": k, "sumber": "ai" });
                    if !hasil.contains(&entri) {
                        hasil.push(entri);
                    }
                }
            }
            Err(e) => return Err(galat(&e)),
        }
    }
    Ok(json!({ "kandidat": hasil }))
}

fn usulan_sinonim_json(u: &UsulanSinonim) -> Value {
    json!({
        "id": u.id, "usaha_id": u.usaha_id, "label": u.label,
        "kata": u.daftar_kata(), "sumber": u.sumber, "status": u.status,
        "dibuat_pada": u.dibuat_pada.as_second(),
    })
}

pub async fn daftar_usulan_sinonim(arg: Value) -> laravel::Result<Value> {
    let mut q = UsulanSinonim::query();
    if let Some(uid) = arg.get("usaha_id").and_then(Value::as_u64) {
        q = q.filter(UsulanSinonim::usaha_id.eq(uid));
    }
    if let Some(st) = arg_str(&arg, "status") {
        q = q.filter(UsulanSinonim::status.eq(st.to_owned()));
    }
    let semua = q.order_by(UsulanSinonim::id.desc()).limit(batas(&arg)).get().await?;
    Ok(json!({ "usulan": semua.iter().map(usulan_sinonim_json).collect::<Vec<_>>() }))
}

pub async fn setujui_usulan_sinonim(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let id = arg_u64(&arg, "usulan_id")?;
    let mut u = UsulanSinonim::find(id)
        .await?
        .ok_or_else(|| galat("usulan sinonim tidak ditemukan"))?;
    if u.status != "menunggu" {
        return Err(galat("Usulan sudah diputuskan"));
    }
    let g = create!(GrupSinonim {
        usaha_id: Some(u.usaha_id),
        label: u.label.as_str(),
        kata: u.kata.as_str(),
        varian_typo: None,
        sumber: "usulan_ai",
        aktif: true,
        dibuat_pada: laravel::now(),
    })
    .await?;
    update!(u { status: "disetujui" }).await?;
    let _ = crate::pengetahuan::tambang::segarkan_status_grup(u.usaha_id).await;
    Ok(grup_sinonim_json(&g))
}

pub async fn tolak_usulan_sinonim(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let id = arg_u64(&arg, "usulan_id")?;
    let mut u = UsulanSinonim::find(id)
        .await?
        .ok_or_else(|| galat("usulan sinonim tidak ditemukan"))?;
    if u.status != "menunggu" {
        return Err(galat("Usulan sudah diputuskan"));
    }
    update!(u { status: "ditolak" }).await?;
    Ok(usulan_sinonim_json(&u))
}

pub async fn daftar_kata_kamus(arg: Value) -> laravel::Result<Value> {
    let usaha_id = arg_u64(&arg, "usaha_id")?;
    wajib_usaha(usaha_id).await?;
    let semua = KataKamus::query()
        .filter(KataKamus::usaha_id.eq(usaha_id))
        .order_by(KataKamus::id.asc())
        .limit(batas(&arg))
        .get()
        .await?;
    Ok(json!({
        "kata": semua.iter().map(|k| json!({
            "id": k.id, "kata": k.kata,
            "frekuensi_dokumen": k.frekuensi_dokumen,
            "frekuensi_chat": k.frekuensi_chat,
            "punya_grup": k.punya_grup,
        })).collect::<Vec<_>>()
    }))
}

// ---------------- Pertanyaan tak terjawab ----------------

fn tak_terjawab_json(t: &PertanyaanTakTerjawab) -> Value {
    json!({
        "id": t.id, "usaha_id": t.usaha_id, "teks": t.teks, "sumber": t.sumber,
        "jumlah_kejadian": t.jumlah_kejadian, "status": t.status,
        "saran_typo": t.saran_typo,
    })
}

pub async fn daftar_tak_terjawab(arg: Value) -> laravel::Result<Value> {
    let mut q = PertanyaanTakTerjawab::query();
    if let Some(uid) = arg.get("usaha_id").and_then(Value::as_u64) {
        q = q.filter(PertanyaanTakTerjawab::usaha_id.eq(uid));
    }
    if let Some(st) = arg_str(&arg, "status") {
        q = q.filter(PertanyaanTakTerjawab::status.eq(st.to_owned()));
    }
    let semua = q
        .order_by(PertanyaanTakTerjawab::id.desc())
        .limit(batas(&arg))
        .get()
        .await?;
    Ok(json!({ "pertanyaan": semua.iter().map(tak_terjawab_json).collect::<Vec<_>>() }))
}

pub async fn aksi_tak_terjawab(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let id = arg_u64(&arg, "pertanyaan_id")?;
    let aksi = arg_str(&arg, "aksi").ok_or_else(|| galat("argumen aksi wajib diisi"))?;
    let mut t = PertanyaanTakTerjawab::find(id)
        .await?
        .ok_or_else(|| galat("pertanyaan tidak ditemukan"))?;
    let usaha_id = t.usaha_id;
    match aksi {
        "abaikan" => {
            update!(t { status: "diabaikan" }).await?;
        }
        "grup_baru" => {
            let label = arg_str(&arg, "label").unwrap_or(&t.teks).to_owned();
            let mut kata = bersihkan_kata(&arg_arr(&arg, "kata").unwrap_or_default());
            if kata.len() < 2 {
                kata = bersihkan_kata(&crate::pengetahuan::sinonim::token_teks(&t.teks));
                if let Some(saran) = t.saran_typo.as_deref() {
                    if let Some(benar) = saran.split('→').nth(1) {
                        let benar = benar.trim().to_owned();
                        if !benar.is_empty() && !kata.contains(&benar) {
                            kata.push(benar);
                        }
                    }
                }
            }
            if kata.len() < 2 {
                return Err(galat("Grup baru butuh minimal 2 kata — isi kata secara manual"));
            }
            create!(GrupSinonim {
                usaha_id: Some(usaha_id),
                label: label.as_str(),
                kata: kata_json(&kata).as_str(),
                varian_typo: None,
                sumber: "tambang_chat",
                aktif: true,
                dibuat_pada: laravel::now(),
            })
            .await?;
            update!(t {
                status: "sudah_dipetakan"
            })
            .await?;
            let _ = crate::pengetahuan::tambang::segarkan_status_grup(usaha_id).await;
        }
        "petakan" => {
            let grup_id = arg_u64(&arg, "grup_id")?;
            let mut g = ambil_grup_milik(grup_id).await?;
            if g.usaha_id != Some(usaha_id) {
                return Err(galat("Grup tujuan bukan milik usaha pertanyaan ini"));
            }
            let mut kata = g.daftar_kata();
            for k in bersihkan_kata(&arg_arr(&arg, "kata").unwrap_or_default()) {
                if !kata.contains(&k) {
                    kata.push(k);
                }
            }
            let kata_s = kata_json(&kata);
            update!(g { kata: kata_s.as_str() }).await?;
            update!(t {
                status: "sudah_dipetakan"
            })
            .await?;
            let _ = crate::pengetahuan::tambang::segarkan_status_grup(usaha_id).await;
        }
        "bank" => {
            let jawaban = arg_str(&arg, "jawaban").ok_or_else(|| galat("jawaban wajib untuk aksi bank"))?;
            create!(BankJawaban {
                usaha_id: usaha_id,
                pemicu: t.teks.as_str(),
                jawaban: jawaban,
                kata_unit: None::<&str>,
                aktif: true,
                dibuat_pada: laravel::now(),
            })
            .await?;
            update!(t {
                status: "sudah_dipetakan"
            })
            .await?;
        }
        lain => return Err(galat(&format!("aksi {lain} tidak dikenal"))),
    }
    Ok(tak_terjawab_json(&t))
}

// ---------------- Template pesan ----------------

pub async fn daftar_template(arg: Value) -> laravel::Result<Value> {
    let mut q = TemplatePesan::query();
    if let Some(uid) = arg.get("usaha_id").and_then(Value::as_u64) {
        q = q.filter(TemplatePesan::usaha_id.eq(uid));
    }
    let semua = q.order_by(TemplatePesan::id.asc()).limit(batas(&arg)).get().await?;
    Ok(json!({ "template": semua.iter().map(template_json).collect::<Vec<_>>() }))
}

pub async fn baca_template(arg: Value) -> laravel::Result<Value> {
    let id = arg_u64(&arg, "template_id")?;
    let t = TemplatePesan::find(id)
        .await?
        .ok_or_else(|| galat("template tidak ditemukan"))?;
    Ok(template_json(&t))
}

pub async fn tambah_template(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let usaha_id = match arg.get("usaha_id").and_then(Value::as_u64) {
        Some(uid) => {
            wajib_usaha(uid).await?;
            uid
        }
        None => Usaha::utama().await?.id,
    };
    let nama = arg_str(&arg, "nama").ok_or_else(|| galat("argumen nama wajib diisi"))?;
    let isi = arg_str(&arg, "isi").ok_or_else(|| galat("argumen isi wajib diisi"))?;
    let bahasa = arg_str(&arg, "bahasa").unwrap_or("id");
    let duplikat = TemplatePesan::query()
        .filter(
            TemplatePesan::usaha_id.eq(usaha_id)
                & TemplatePesan::nama.eq(nama)
                & TemplatePesan::bahasa.eq(bahasa)
                & TemplatePesan::aktif.eq(true),
        )
        .count()
        .await
        .unwrap_or(0);
    if duplikat > 0 {
        return Err(galat("Template dengan nama dan bahasa itu sudah ada di usaha ini"));
    }
    let t = create!(TemplatePesan {
        usaha_id: usaha_id,
        nama: nama,
        bahasa: bahasa,
        isi: isi,
        dibuat_pada: laravel::now(),
    })
    .await?;
    Ok(template_json(&t))
}

pub async fn ubah_template(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let id = arg_u64(&arg, "template_id")?;
    let mut t = TemplatePesan::find(id)
        .await?
        .ok_or_else(|| galat("template tidak ditemukan"))?;
    if let Some(v) = arg_str(&arg, "nama") {
        update!(t { nama: v }).await?;
    }
    if let Some(v) = arg_str(&arg, "bahasa") {
        update!(t { bahasa: v }).await?;
    }
    if let Some(v) = arg_str(&arg, "isi") {
        update!(t { isi: v }).await?;
    }
    if let Some(aktif) = arg_bool(&arg, "aktif") {
        update!(t { aktif: aktif }).await?;
    }
    Ok(template_json(&t))
}

pub async fn hapus_template(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let id = arg_u64(&arg, "template_id")?;
    let t = TemplatePesan::find(id)
        .await?
        .ok_or_else(|| galat("template tidak ditemukan"))?;
    t.delete().await?;
    Ok(json!({ "terhapus": true, "template_id": id }))
}

// ---------------- Grup WhatsApp ----------------

fn jam_valid(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 5
        && b[2] == b':'
        && b[..2].iter().all(|c| c.is_ascii_digit())
        && b[3..].iter().all(|c| c.is_ascii_digit())
        && s[..2].parse::<u32>().map(|j| j < 24).unwrap_or(false)
        && s[3..].parse::<u32>().map(|m| m < 60).unwrap_or(false)
}

pub async fn ubah_grup(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let id = arg_u64(&arg, "grup_id")?;
    let mut g = Grup::find(id).await?.ok_or_else(|| galat("grup tidak ditemukan"))?;
    if arg_bool(&arg, "lepas_usaha") == Some(true) {
        update!(g { usaha_id: None::<u64> }).await?;
    } else if let Some(uid) = arg.get("usaha_id").and_then(Value::as_u64) {
        wajib_usaha(uid).await?;
        update!(g { usaha_id: Some(uid) }).await?;
    }
    if let Some(v) = arg_bool(&arg, "direkam") {
        update!(g { direkam: v }).await?;
    }
    if let Some(jam) = arg.get("jam_terbit") {
        match jam.as_str().map(str::trim) {
            Some("") | None => {
                update!(g {
                    jam_terbit: None::<String>
                })
                .await?
            }
            Some(j) if jam_valid(j) => update!(g { jam_terbit: Some(j) }).await?,
            Some(_) => return Err(galat("jam_terbit harus format HH:MM")),
        }
    }
    if let Some(v) = arg.get("template_report") {
        let nilai = v.as_str().map(str::trim).filter(|s| !s.is_empty());
        update!(g { template_report: nilai }).await?;
    }
    if let Some(v) = arg.get("gaya_bahasa") {
        let nilai = v.as_str().map(str::trim).filter(|s| !s.is_empty());
        update!(g { gaya_bahasa: nilai }).await?;
    }
    if let Some(aktif) = arg_bool(&arg, "aktif") {
        update!(g { aktif: aktif }).await?;
    }
    let nomor = Nomor::find(g.nomor_id).await.ok().flatten();
    Ok(json!({
        "id": g.id, "jid": g.jid, "nama": g.nama, "nomor_id": g.nomor_id,
        "nomor": nomor.as_ref().map(|n| samarkan_nomor(&n.nomor)),
        "usaha_id": g.usaha_id, "direkam": g.direkam,
        "jam_terbit": g.jam_terbit, "template_report": g.template_report,
        "gaya_bahasa": g.gaya_bahasa, "aktif": g.aktif,
    }))
}

pub async fn buat_report_grup(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let grup_id = arg_u64(&arg, "grup_id")?;
    let r = crate::report::buat(grup_id).await.map_err(|e| galat(&e))?;
    Ok(report_json(&r).await)
}

// ---------------- Usulan bank dari latihan ----------------

fn usulan_bank_json(u: &UsulanBank) -> Value {
    json!({
        "id": u.id, "sesi_id": u.sesi_id, "pemicu": u.pemicu,
        "jawaban": u.jawaban, "kata_unit": u.kata_unit, "status": u.status,
        "bank_jawaban_id": u.bank_jawaban_id,
    })
}

async fn ambil_usulan_bank(sesi_id: u64, usulan_id: u64) -> laravel::Result<UsulanBank> {
    let u = UsulanBank::find(usulan_id)
        .await?
        .ok_or_else(|| galat("usulan bank tidak ditemukan"))?;
    if u.sesi_id != sesi_id {
        return Err(galat("usulan bank tidak ditemukan di sesi ini"));
    }
    Ok(u)
}

pub async fn daftar_usulan_bank(arg: Value) -> laravel::Result<Value> {
    let sesi_id = arg_u64(&arg, "sesi_id")?;
    let semua = UsulanBank::query()
        .filter(UsulanBank::sesi_id.eq(sesi_id))
        .order_by(UsulanBank::id.asc())
        .limit(batas(&arg))
        .get()
        .await?;
    Ok(json!({ "usulan": semua.iter().map(usulan_bank_json).collect::<Vec<_>>() }))
}

pub async fn setujui_usulan_bank(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let sesi_id = arg_u64(&arg, "sesi_id")?;
    let usulan_id = arg_u64(&arg, "usulan_id")?;
    let mut u = ambil_usulan_bank(sesi_id, usulan_id).await?;
    if u.status != "menunggu" {
        return Err(galat("Usulan sudah diputuskan"));
    }
    let sesi = SesiLatihan::find(sesi_id)
        .await?
        .ok_or_else(|| galat("sesi latihan tidak ditemukan"))?;
    let bank = create!(BankJawaban {
        usaha_id: sesi.usaha_id,
        pemicu: u.pemicu.as_str(),
        jawaban: u.jawaban.as_str(),
        kata_unit: u.kata_unit.as_deref(),
        aktif: true,
        dibuat_pada: laravel::now(),
    })
    .await?;
    let bank_id = bank.id;
    update!(u {
        status: "disetujui",
        bank_jawaban_id: Some(bank_id)
    })
    .await?;
    Ok(usulan_bank_json(&u))
}

pub async fn tolak_usulan_bank(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let sesi_id = arg_u64(&arg, "sesi_id")?;
    let usulan_id = arg_u64(&arg, "usulan_id")?;
    let mut u = ambil_usulan_bank(sesi_id, usulan_id).await?;
    if u.status != "menunggu" {
        return Err(galat("Usulan sudah diputuskan"));
    }
    update!(u { status: "ditolak" }).await?;
    Ok(usulan_bank_json(&u))
}

// ---------------- Pengaturan ----------------

pub async fn baca_pengaturan(_arg: Value) -> laravel::Result<Value> {
    let s = Pengaturan::ambil().await?;
    Ok(json!({
        "mode_jalur": s.mode_jalur.as_str(),
        "mode_usaha": s.mode_usaha.as_str(),
        "nomor_pemilik": s.nomor_pemilik,
        "autoreply_kata_handoff": crate::autoreply::kata_handoff().await,
        "autoreply_jeda_detik": crate::autoreply::jeda_detik().await,
    }))
}

pub async fn ubah_pengaturan(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    if let Some(v) = arg_str(&arg, "mode_jalur") {
        let mode =
            ModeJalur::parse(v).ok_or_else(|| galat("mode_jalur harus salah satu dari: cloud, baileys, campuran"))?;
        Pengaturan::simpan("mode_jalur", mode.as_str())
            .await
            .map_err(|_| galat("Pengaturan tidak bisa disimpan"))?;
    }
    if let Some(v) = arg_str(&arg, "mode_usaha") {
        let mode = ModeUsaha::parse(v).ok_or_else(|| galat("mode_usaha harus salah satu dari: satu, multi"))?;
        Pengaturan::simpan("mode_usaha", mode.as_str())
            .await
            .map_err(|_| galat("Pengaturan tidak bisa disimpan"))?;
    }
    if let Some(v) = arg.get("nomor_pemilik") {
        match v.as_str().map(str::trim) {
            Some("") | None => {
                let _ = Pengaturan::hapus("nomor_pemilik").await;
            }
            Some(n) => {
                if !nomor_valid(n) {
                    return Err(galat("nomor_pemilik harus berformat 62 diikuti 8-13 digit"));
                }
                Pengaturan::simpan("nomor_pemilik", n)
                    .await
                    .map_err(|_| galat("Pengaturan tidak bisa disimpan"))?;
            }
        }
    }
    if let Some(kata) = arg_arr(&arg, "autoreply_kata_handoff") {
        let bersih: Vec<String> = kata
            .iter()
            .map(|k| k.trim().to_lowercase())
            .filter(|k| !k.is_empty())
            .collect();
        let nilai = serde_json::to_string(&bersih).unwrap_or_else(|_| "[]".to_owned());
        Pengaturan::simpan("autoreply.kata_handoff", &nilai)
            .await
            .map_err(|_| galat("Pengaturan tidak bisa disimpan"))?;
    }
    if let Some(jeda) = arg.get("autoreply_jeda_detik").and_then(Value::as_i64) {
        if jeda < 0 {
            return Err(galat("autoreply_jeda_detik tidak boleh negatif"));
        }
        Pengaturan::simpan("autoreply.jeda_detik", &jeda.to_string())
            .await
            .map_err(|_| galat("Pengaturan tidak bisa disimpan"))?;
    }
    baca_pengaturan(json!({})).await
}

// ---------------- Token MCP statis & klien OAuth (baca + cabut) ----------------

pub async fn daftar_token_mcp(_arg: Value) -> laravel::Result<Value> {
    let semua = TokenMcp::query().order_by(TokenMcp::id.asc()).get().await?;
    Ok(json!({
        "token": semua.iter().map(|t| json!({
            "id": t.id, "nama": t.nama, "cakupan": t.cakupan,
            "kedaluwarsa_pada": t.kedaluwarsa_pada.as_ref().map(|x| x.as_second()),
            "terlindungi": t.terlindungi,
            "terakhir_dipakai_pada": t.terakhir_dipakai_pada.as_ref().map(|x| x.as_second()),
            "dicabut_pada": t.dicabut_pada.as_ref().map(|x| x.as_second()),
        })).collect::<Vec<_>>()
    }))
}

pub async fn cabut_token_mcp(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let id = arg_u64(&arg, "token_id")?;
    let mut t = TokenMcp::find(id)
        .await?
        .ok_or_else(|| galat("token MCP tidak ditemukan"))?;
    if t.dicabut_pada.is_none() {
        update!(t {
            dicabut_pada: laravel::now()
        })
        .await?;
    }
    Ok(json!({ "dicabut": true, "token_id": id }))
}

pub async fn daftar_klien_oauth(_arg: Value) -> laravel::Result<Value> {
    let semua = OauthKlien::query().order_by(OauthKlien::id.asc()).get().await?;
    let mut daftar = Vec::new();
    for k in &semua {
        let token = OauthToken::query()
            .filter(OauthToken::klien_id.eq(k.id))
            .get()
            .await
            .unwrap_or_default();
        let aktif = token.iter().filter(|t| t.berlaku()).count();
        let terakhir = token
            .iter()
            .filter_map(|t| t.terakhir_dipakai_pada.as_ref().map(|x| x.as_second()))
            .max();
        daftar.push(json!({
            "id": k.id, "client_id": k.client_id, "nama": k.nama,
            "redirect_uris": k.daftar_redirect(), "cakupan": k.cakupan,
            "terlindungi": k.terlindungi,
            "dibuat_pada": k.dibuat_pada.as_second(),
            "dicabut_pada": k.dicabut_pada.as_ref().map(|x| x.as_second()),
            "token_aktif": aktif, "terakhir_dipakai_pada": terakhir,
        }));
    }
    Ok(json!({ "klien": daftar }))
}

pub async fn cabut_klien_oauth(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let id = arg_u64(&arg, "klien_id")?;
    let mut k = OauthKlien::find(id)
        .await?
        .ok_or_else(|| galat("klien OAuth tidak ditemukan"))?;
    if k.dicabut_pada.is_none() {
        update!(k {
            dicabut_pada: laravel::now()
        })
        .await?;
    }
    let token = OauthToken::query()
        .filter(OauthToken::klien_id.eq(id))
        .get()
        .await
        .unwrap_or_default();
    for mut t in token {
        if t.dicabut_pada.is_none() {
            let _ = update!(t {
                dicabut_pada: laravel::now()
            })
            .await;
        }
    }
    Ok(json!({ "dicabut": true, "klien_id": id }))
}

// ---------------- Percakapan: kirim template ----------------

pub async fn kirim_balasan_template(arg: Value) -> laravel::Result<Value> {
    wajib_alasan(&arg)?;
    let id = arg_u64(&arg, "percakapan_id")?;
    let template_id = arg_u64(&arg, "template_id")?;
    let p = Percakapan::find(id)
        .await?
        .ok_or_else(|| galat("percakapan tidak ditemukan"))?;
    let n = Nomor::find(p.nomor_id)
        .await?
        .ok_or_else(|| galat("nomor percakapan tidak ditemukan"))?;
    let t = TemplatePesan::find(template_id)
        .await?
        .filter(|t| t.aktif)
        .ok_or_else(|| galat("template tidak ditemukan"))?;
    let parameter = arg_arr(&arg, "parameter").unwrap_or_default();
    let pesan = crate::percakapan::balas_template(&p, &n, &t, &parameter)
        .await
        .map_err(|e| galat(&e.pesan()))?;
    Ok(json!({ "terkirim": true, "pesan_id": pesan.id, "percakapan_id": p.id }))
}

// ---------------- Pendaftaran + skema ----------------

macro_rules! alat {
    ($nama:literal, $deskripsi:literal, $tingkat:expr, $fungsi:path) => {
        AlatDef {
            nama: $nama,
            deskripsi: $deskripsi,
            tingkat: $tingkat,
            panggil: |arg| Box::pin($fungsi(arg)),
        }
    };
}

pub fn daftar() -> Vec<AlatDef> {
    use Tingkat::{Baca, Hapus, Tulis};
    vec![
        // Usaha
        alat!("baca_usaha", "Baca satu usaha", Baca, baca_usaha),
        alat!("tambah_usaha", "Tambah usaha baru (mode multi)", Tulis, tambah_usaha),
        alat!("ubah_usaha", "Ubah nama/aktif/gaya bahasa usaha", Tulis, ubah_usaha),
        alat!(
            "hapus_usaha",
            "Hapus permanen satu usaha + seluruh datanya",
            Hapus,
            hapus_usaha
        ),
        // Persona
        alat!(
            "ambil_persona",
            "Baca persona CS satu usaha (null bila belum diatur)",
            Baca,
            ambil_persona
        ),
        alat!(
            "ubah_persona",
            "Buat/ubah persona CS satu usaha (nama, karakter, gaya bahasa, instruksi wajib, larangan)",
            Tulis,
            ubah_persona
        ),
        // Nomor
        alat!("baca_nomor", "Baca satu nomor WA (tersamar)", Baca, baca_nomor),
        alat!(
            "tambah_nomor",
            "Tautkan nomor unofficial baru lewat gateway (QR/pairing)",
            Tulis,
            tambah_nomor
        ),
        alat!(
            "ubah_nomor",
            "Ubah tempelan usaha (usaha_ids + usaha_utama_id, atau usaha_id tunggal)/label/auto-reply/aktif (sakelar penerima chat) satu nomor",
            Tulis,
            ubah_nomor
        ),
        alat!(
            "putus_nomor",
            "Putuskan sesi nomor unofficial di gateway (kredensial dipertahankan, baris tetap ada)",
            Tulis,
            putus_nomor
        ),
        alat!(
            "hapus_nomor",
            "Lepas nomor unofficial dari gateway & WaBotLearning",
            Hapus,
            hapus_nomor
        ),
        // Provider & fungsi AI
        alat!(
            "daftar_provider",
            "Daftar provider AI (rahasia tersamar)",
            Baca,
            daftar_provider
        ),
        alat!(
            "baca_provider",
            "Baca satu provider AI (rahasia tersamar)",
            Baca,
            baca_provider
        ),
        alat!("tambah_provider", "Tambah provider AI baru", Tulis, tambah_provider),
        alat!(
            "ubah_provider",
            "Ubah provider AI (nama, base_url, api_key, aktif)",
            Tulis,
            ubah_provider
        ),
        alat!(
            "hapus_provider",
            "Hapus permanen satu provider AI",
            Hapus,
            hapus_provider
        ),
        alat!(
            "deteksi_model_provider",
            "Deteksi & simpan daftar model satu provider",
            Tulis,
            deteksi_model_provider
        ),
        alat!(
            "daftar_fungsi_ai",
            "Daftar pemetaan fungsi AI ke provider+model",
            Baca,
            daftar_fungsi_ai
        ),
        alat!(
            "ubah_fungsi_ai",
            "Atur provider+model untuk satu fungsi AI",
            Tulis,
            ubah_fungsi_ai
        ),
        // Bank
        alat!("daftar_bank", "Daftar bank jawaban (bisa per usaha)", Baca, daftar_bank),
        alat!(
            "hapus_bank",
            "Hapus permanen satu entri bank jawaban",
            Hapus,
            hapus_bank
        ),
        // Sumber data & fakta
        alat!(
            "daftar_sumber",
            "Daftar sumber data (token tersamar)",
            Baca,
            daftar_sumber
        ),
        alat!(
            "baca_sumber",
            "Baca satu sumber data (token tersamar)",
            Baca,
            baca_sumber
        ),
        alat!(
            "tambah_sumber",
            "Tambah sumber data baru untuk satu usaha",
            Tulis,
            tambah_sumber
        ),
        alat!("ubah_sumber", "Ubah sumber data", Tulis, ubah_sumber),
        alat!("hapus_sumber", "Hapus permanen satu sumber data", Hapus, hapus_sumber),
        alat!(
            "daftar_fakta",
            "Daftar fakta sumber data (nilai placeholder)",
            Baca,
            daftar_fakta
        ),
        alat!(
            "ubah_fakta",
            "Ubah nilai/label/aktif fakta; tandai/selesaikan perlu_ditinjau",
            Tulis,
            ubah_fakta
        ),
        alat!(
            "hapus_fakta",
            "Hapus permanen satu fakta sumber data",
            Hapus,
            hapus_fakta
        ),
        alat!(
            "daftar_usulan_sumber",
            "Daftar usulan fakta hasil ekstrak dokumen",
            Baca,
            daftar_usulan_sumber
        ),
        alat!(
            "setujui_usulan_sumber",
            "Setujui usulan fakta menjadi fakta resmi (konflik kunci ditangani eksplisit)",
            Tulis,
            setujui_usulan_sumber
        ),
        alat!(
            "tolak_usulan_sumber",
            "Tolak usulan fakta hasil ekstrak",
            Tulis,
            tolak_usulan_sumber
        ),
        // Dokumen
        alat!(
            "daftar_dokumen",
            "Daftar dokumen pengetahuan (bisa per usaha)",
            Baca,
            daftar_dokumen
        ),
        alat!(
            "baca_dokumen",
            "Baca metadata dokumen + potongan pertamanya",
            Baca,
            baca_dokumen
        ),
        alat!("ubah_dokumen", "Ubah nama/aktif dokumen", Tulis, ubah_dokumen),
        alat!(
            "proses_ulang_dokumen",
            "Proses ulang dokumen dari berkas tersimpan",
            Tulis,
            proses_ulang_dokumen
        ),
        alat!(
            "ekstrak_sumber_dokumen",
            "Ekstrak fakta dari dokumen menjadi usulan sumber data (AI)",
            Tulis,
            ekstrak_sumber_dokumen
        ),
        // Sinonim & kamus
        alat!(
            "ubah_sinonim",
            "Ubah grup sinonim milik usaha (kamus dasar terkunci)",
            Tulis,
            ubah_sinonim
        ),
        alat!(
            "hapus_sinonim",
            "Hapus permanen grup sinonim milik usaha",
            Hapus,
            hapus_sinonim
        ),
        alat!(
            "cari_sinonim",
            "Cari kandidat sinonim (lokal; pakai_ai=true menambah kandidat AI)",
            Baca,
            cari_sinonim
        ),
        alat!(
            "daftar_usulan_sinonim",
            "Daftar usulan sinonim (AI/juri)",
            Baca,
            daftar_usulan_sinonim
        ),
        alat!(
            "setujui_usulan_sinonim",
            "Setujui usulan sinonim menjadi grup resmi",
            Tulis,
            setujui_usulan_sinonim
        ),
        alat!(
            "tolak_usulan_sinonim",
            "Tolak usulan sinonim",
            Tulis,
            tolak_usulan_sinonim
        ),
        alat!(
            "daftar_kata_kamus",
            "Daftar kata kamus hasil tambang satu usaha",
            Baca,
            daftar_kata_kamus
        ),
        alat!(
            "daftar_tak_terjawab",
            "Daftar pertanyaan tak terjawab",
            Baca,
            daftar_tak_terjawab
        ),
        alat!(
            "aksi_tak_terjawab",
            "Tindak pertanyaan tak terjawab: abaikan/grup_baru/petakan/bank",
            Tulis,
            aksi_tak_terjawab
        ),
        // Template
        alat!(
            "daftar_template",
            "Daftar template pesan (bisa per usaha)",
            Baca,
            daftar_template
        ),
        alat!("baca_template", "Baca satu template pesan", Baca, baca_template),
        alat!("tambah_template", "Tambah template pesan baru", Tulis, tambah_template),
        alat!("ubah_template", "Ubah template pesan", Tulis, ubah_template),
        alat!(
            "hapus_template",
            "Hapus permanen satu template pesan",
            Hapus,
            hapus_template
        ),
        // Grup & report
        alat!(
            "ubah_grup",
            "Ubah grup WA (usaha, direkam, jam terbit, template report, aktif)",
            Tulis,
            ubah_grup
        ),
        alat!(
            "buat_report_grup",
            "Buat draf report baru untuk satu grup",
            Tulis,
            buat_report_grup
        ),
        // Usulan bank dari latihan
        alat!(
            "daftar_usulan_bank",
            "Daftar usulan bank dari satu sesi latihan",
            Baca,
            daftar_usulan_bank
        ),
        alat!(
            "setujui_usulan_bank",
            "Setujui usulan bank latihan menjadi bank jawaban",
            Tulis,
            setujui_usulan_bank
        ),
        alat!(
            "tolak_usulan_bank",
            "Tolak usulan bank latihan",
            Tulis,
            tolak_usulan_bank
        ),
        // Pengaturan
        alat!("baca_pengaturan", "Baca pengaturan WaBotLearning", Baca, baca_pengaturan),
        alat!(
            "ubah_pengaturan",
            "Ubah pengaturan (mode jalur/usaha, nomor pemilik, kata handoff, jeda auto-reply)",
            Tulis,
            ubah_pengaturan
        ),
        // Token & klien MCP
        alat!(
            "daftar_token_mcp",
            "Daftar token MCP statis (lama)",
            Baca,
            daftar_token_mcp
        ),
        alat!(
            "cabut_token_mcp",
            "Cabut satu token MCP statis (butuh mcp:hapus + mcp:admin; token terlindungi hanya bisa dicabut dari panel)",
            Hapus,
            cabut_token_mcp
        ),
        alat!(
            "daftar_klien_oauth",
            "Daftar klien OAuth MCP yang terhubung",
            Baca,
            daftar_klien_oauth
        ),
        alat!(
            "cabut_klien_oauth",
            "Cabut klien OAuth + semua tokennya (butuh mcp:hapus + mcp:admin; klien terlindungi hanya bisa dicabut dari panel)",
            Hapus,
            cabut_klien_oauth
        ),
        // Percakapan
        alat!(
            "kirim_balasan_template",
            "Kirim balasan template ke percakapan (boleh di luar jendela 24 jam)",
            Tulis,
            kirim_balasan_template
        ),
    ]
}

pub fn skema(nama: &str) -> Option<Value> {
    fn angka(nama: &'static str, ket: &'static str) -> (&'static str, Value) {
        (nama, json!({ "type": "integer", "description": ket }))
    }
    fn teks(nama: &'static str, ket: &'static str) -> (&'static str, Value) {
        (nama, json!({ "type": "string", "description": ket }))
    }
    fn boolp(nama: &'static str, ket: &'static str) -> (&'static str, Value) {
        (nama, json!({ "type": "boolean", "description": ket }))
    }
    fn arr(nama: &'static str, ket: &'static str) -> (&'static str, Value) {
        (
            nama,
            json!({ "type": "array", "items": { "type": "string" }, "description": ket }),
        )
    }
    fn alasan() -> (&'static str, Value) {
        teks("alasan", "Alasan melakukan aksi ini (wajib, tercatat di jejak audit)")
    }
    fn batasp() -> (&'static str, Value) {
        angka("batas", "Jumlah maksimum (bawaan 20, maks 100)")
    }
    let (mut props, mut wajib): (Vec<(&str, Value)>, Vec<&str>) = (Vec::new(), Vec::new());
    match nama {
        "baca_usaha" => {
            props.push(angka("usaha_id", "ID usaha"));
            wajib.push("usaha_id");
        }
        "tambah_usaha" => {
            props.push(teks("nama", "Nama usaha"));
            props.push(alasan());
            wajib.extend(["nama", "alasan"]);
        }
        "ubah_usaha" => {
            props.push(angka("usaha_id", "ID usaha"));
            props.push(teks("nama", "Nama baru (opsional)"));
            props.push(boolp("aktif", "Status aktif baru (opsional)"));
            props.push(teks("gaya_bahasa", "Gaya bahasa baru (opsional; kosong = hapus)"));
            props.push(alasan());
            wajib.extend(["usaha_id", "alasan"]);
        }
        "hapus_usaha" => {
            props.push(angka("usaha_id", "ID usaha"));
            props.push(alasan());
            wajib.extend(["usaha_id", "alasan"]);
        }
        "ambil_persona" => {
            props.push(angka("usaha_id", "ID usaha"));
            wajib.push("usaha_id");
        }
        "ubah_persona" => {
            props.push(angka("usaha_id", "ID usaha"));
            props.push(teks("nama", "Nama bot (wajib saat membuat persona baru)"));
            props.push(teks("karakter", "Deskripsi karakter/kepribadian bot (opsional)"));
            props.push(teks(
                "gaya_bahasa",
                "Gaya bahasa, kata ganti diri, dan cara menyapa pelanggan (opsional)",
            ));
            props.push(teks(
                "instruksi_wajib",
                "Instruksi wajib dari pemilik (opsional; kosong = hapus)",
            ));
            props.push(teks("larangan", "Larangan untuk bot (opsional; kosong = hapus)"));
            props.push(alasan());
            wajib.extend(["usaha_id", "alasan"]);
        }
        "baca_nomor" => {
            props.push(angka("nomor_id", "ID nomor"));
            wajib.push("nomor_id");
        }
        "tambah_nomor" => {
            props.push(teks("nomor", "Nomor WA (format 62…)"));
            props.push(alasan());
            wajib.extend(["nomor", "alasan"]);
        }
        "ubah_nomor" => {
            props.push(angka("nomor_id", "ID nomor"));
            props.push(angka("usaha_id", "ID usaha baru (opsional)"));
            props.push(teks("label", "Label baru (opsional; kosong = hapus)"));
            props.push(boolp(
                "dipakai_sistem_lama",
                "Tandai masih dipakai sistem lama (opsional)",
            ));
            props.push(boolp("auto_reply", "Nyalakan/matikan auto-reply (opsional)"));
            props.push(alasan());
            wajib.extend(["nomor_id", "alasan"]);
        }
        "putus_nomor" | "hapus_nomor" => {
            props.push(angka("nomor_id", "ID nomor"));
            props.push(alasan());
            wajib.extend(["nomor_id", "alasan"]);
        }
        "daftar_provider" | "daftar_token_mcp" => {
            if nama == "daftar_provider" {
                props.push(batasp());
            }
        }
        "baca_provider" => {
            props.push(angka("provider_id", "ID provider AI"));
            wajib.push("provider_id");
        }
        "tambah_provider" => {
            props.push(teks("nama", "Nama provider"));
            props.push(teks("metode_auth", "api_key atau oauth (bawaan api_key)"));
            props.push(teks(
                "jenis_preset",
                "Preset: claude/codex/antigravity/grok/custom (opsional)",
            ));
            props.push(teks("base_url", "Base URL API (opsional)"));
            props.push(teks(
                "api_key",
                "API key (opsional; tersimpan terenkripsi, tak pernah ditampilkan utuh)",
            ));
            props.push(boolp("aktif", "Aktif (bawaan true)"));
            props.push(alasan());
            wajib.extend(["nama", "alasan"]);
        }
        "ubah_provider" => {
            props.push(angka("provider_id", "ID provider AI"));
            props.push(teks("nama", "Nama baru (opsional)"));
            props.push(teks("metode_auth", "api_key atau oauth (opsional)"));
            props.push(teks("jenis_preset", "Preset baru (opsional)"));
            props.push(teks("base_url", "Base URL baru (opsional; kosong = hapus)"));
            props.push(teks("api_key", "API key baru (opsional)"));
            props.push(boolp("aktif", "Status aktif baru (opsional)"));
            props.push(alasan());
            wajib.extend(["provider_id", "alasan"]);
        }
        "hapus_provider" | "deteksi_model_provider" => {
            props.push(angka("provider_id", "ID provider AI"));
            props.push(alasan());
            wajib.extend(["provider_id", "alasan"]);
        }
        "daftar_fungsi_ai" | "baca_pengaturan" | "daftar_klien_oauth" => {}
        "ubah_fungsi_ai" => {
            props.push(teks("fungsi", "Nama fungsi: balas/siswa/juri/report/sinonim/ekstrak"));
            props.push(angka("provider_ai_id", "ID provider (kosong/null = lepas)"));
            props.push(teks("model", "Nama model (opsional)"));
            props.push(alasan());
            wajib.extend(["fungsi", "alasan"]);
        }
        "daftar_bank" | "daftar_sumber" | "daftar_fakta" | "daftar_template" => {
            props.push(angka("usaha_id", "Saring per usaha (opsional)"));
            props.push(batasp());
        }
        "hapus_bank" => {
            props.push(angka("bank_id", "ID bank jawaban"));
            props.push(alasan());
            wajib.extend(["bank_id", "alasan"]);
        }
        "baca_sumber" => {
            props.push(angka("sumber_id", "ID sumber data"));
            wajib.push("sumber_id");
        }
        "tambah_sumber" => {
            props.push(angka("usaha_id", "ID usaha"));
            props.push(teks("nama", "Nama sumber"));
            props.push(teks("url", "URL sumber"));
            props.push(teks("jenis", "http atau mcp (bawaan http)"));
            props.push(teks("token", "Token sumber (opsional; terenkripsi)"));
            props.push(boolp("aktif", "Aktif (bawaan true)"));
            props.push(alasan());
            wajib.extend(["usaha_id", "nama", "url", "alasan"]);
        }
        "ubah_sumber" => {
            props.push(angka("sumber_id", "ID sumber data"));
            props.push(teks("nama", "Nama baru (opsional)"));
            props.push(teks("jenis", "http atau mcp (opsional)"));
            props.push(teks("url", "URL baru (opsional)"));
            props.push(teks("token", "Token baru (opsional)"));
            props.push(boolp("aktif", "Status aktif baru (opsional)"));
            props.push(alasan());
            wajib.extend(["sumber_id", "alasan"]);
        }
        "hapus_sumber" => {
            props.push(angka("sumber_id", "ID sumber data"));
            props.push(alasan());
            wajib.extend(["sumber_id", "alasan"]);
        }
        "ubah_fakta" => {
            props.push(angka("fakta_id", "ID fakta"));
            props.push(teks("nilai", "Nilai baru (opsional)"));
            props.push(teks("label", "Label baru (opsional)"));
            props.push(boolp("aktif", "Status aktif baru (opsional)"));
            props.push(boolp(
                "perlu_ditinjau",
                "Setel/selesaikan tanda perlu ditinjau (opsional)",
            ));
            props.push(alasan());
            wajib.extend(["fakta_id", "alasan"]);
        }
        "hapus_fakta" => {
            props.push(angka("fakta_id", "ID fakta"));
            props.push(alasan());
            wajib.extend(["fakta_id", "alasan"]);
        }
        "daftar_usulan_sumber" | "daftar_usulan_sinonim" | "daftar_tak_terjawab" => {
            props.push(angka("usaha_id", "Saring per usaha (opsional)"));
            props.push(teks("status", "Saring status (opsional)"));
            props.push(batasp());
        }
        "setujui_usulan_sumber" => {
            props.push(angka("usulan_id", "ID usulan sumber data"));
            props.push(teks("konflik", "Bila kunci sudah dipakai: ganti atau nama_baru"));
            props.push(teks("kunci_baru", "Kunci pengganti untuk konflik nama_baru"));
            props.push(alasan());
            wajib.extend(["usulan_id", "alasan"]);
        }
        "tolak_usulan_sumber" | "setujui_usulan_sinonim" | "tolak_usulan_sinonim" => {
            props.push(angka("usulan_id", "ID usulan"));
            props.push(alasan());
            wajib.extend(["usulan_id", "alasan"]);
        }
        "daftar_dokumen" => {
            props.push(angka("usaha_id", "Saring per usaha (opsional)"));
            props.push(batasp());
        }
        "baca_dokumen" => {
            props.push(angka("dokumen_id", "ID dokumen"));
            wajib.push("dokumen_id");
        }
        "ubah_dokumen" => {
            props.push(angka("dokumen_id", "ID dokumen"));
            props.push(teks("nama", "Nama baru (opsional)"));
            props.push(boolp("aktif", "Status aktif baru (opsional)"));
            props.push(alasan());
            wajib.extend(["dokumen_id", "alasan"]);
        }
        "proses_ulang_dokumen" => {
            props.push(angka("dokumen_id", "ID dokumen"));
            props.push(alasan());
            wajib.extend(["dokumen_id", "alasan"]);
        }
        "ekstrak_sumber_dokumen" => {
            props.push(angka("dokumen_id", "ID dokumen (harus berstatus siap)"));
            props.push(teks(
                "fokus",
                "Fokus ekstraksi, mis. \"ambil tanggal, lokasi, jam, dan kuota acara\" (opsional)",
            ));
            props.push(alasan());
            wajib.extend(["dokumen_id", "alasan"]);
        }
        "ubah_sinonim" => {
            props.push(angka("grup_id", "ID grup sinonim"));
            props.push(teks("label", "Label baru (opsional)"));
            props.push(arr("kata", "Daftar kata/frasa setara baru (opsional, min 2)"));
            props.push(arr("varian_typo", "Daftar varian typo baru (opsional)"));
            props.push(boolp("aktif", "Status aktif baru (opsional)"));
            props.push(alasan());
            wajib.extend(["grup_id", "alasan"]);
        }
        "hapus_sinonim" => {
            props.push(angka("grup_id", "ID grup sinonim"));
            props.push(alasan());
            wajib.extend(["grup_id", "alasan"]);
        }
        "cari_sinonim" => {
            props.push(angka("usaha_id", "ID usaha"));
            props.push(teks("kata", "Kata/frasa yang dicari sinonimnya"));
            props.push(boolp("pakai_ai", "Tambahkan kandidat dari AI (bawaan false)"));
            wajib.extend(["usaha_id", "kata"]);
        }
        "daftar_kata_kamus" => {
            props.push(angka("usaha_id", "ID usaha"));
            props.push(batasp());
            wajib.push("usaha_id");
        }
        "aksi_tak_terjawab" => {
            props.push(angka("pertanyaan_id", "ID pertanyaan tak terjawab"));
            props.push(teks("aksi", "abaikan | grup_baru | petakan | bank"));
            props.push(teks("label", "Label grup baru (untuk grup_baru, opsional)"));
            props.push(arr("kata", "Kata/frasa setara (untuk grup_baru/petakan, opsional)"));
            props.push(angka("grup_id", "ID grup tujuan (wajib untuk petakan)"));
            props.push(teks("jawaban", "Jawaban bank (wajib untuk bank)"));
            props.push(alasan());
            wajib.extend(["pertanyaan_id", "aksi", "alasan"]);
        }
        "baca_template" => {
            props.push(angka("template_id", "ID template"));
            wajib.push("template_id");
        }
        "tambah_template" => {
            props.push(angka(
                "usaha_id",
                "ID usaha (opsional; bawaan usaha Utama pada mode satu)",
            ));
            props.push(teks("nama", "Nama template"));
            props.push(teks("isi", "Isi template ({{1}}, {{2}}, … untuk parameter)"));
            props.push(teks("bahasa", "Kode bahasa (bawaan id)"));
            props.push(alasan());
            wajib.extend(["nama", "isi", "alasan"]);
        }
        "ubah_template" => {
            props.push(angka("template_id", "ID template"));
            props.push(teks("nama", "Nama baru (opsional)"));
            props.push(teks("bahasa", "Bahasa baru (opsional)"));
            props.push(teks("isi", "Isi baru (opsional)"));
            props.push(boolp("aktif", "Status aktif baru (opsional)"));
            props.push(alasan());
            wajib.extend(["template_id", "alasan"]);
        }
        "hapus_template" => {
            props.push(angka("template_id", "ID template"));
            props.push(alasan());
            wajib.extend(["template_id", "alasan"]);
        }
        "ubah_grup" => {
            props.push(angka("grup_id", "ID grup"));
            props.push(angka("usaha_id", "ID usaha baru (opsional)"));
            props.push(boolp("lepas_usaha", "Lepaskan grup dari usaha (opsional)"));
            props.push(boolp("direkam", "Rekam pesan grup (opsional)"));
            props.push(teks("jam_terbit", "Jam terbit report HH:MM (opsional; kosong = hapus)"));
            props.push(teks("template_report", "Template report (opsional; kosong = hapus)"));
            props.push(teks("gaya_bahasa", "Gaya bahasa report (opsional; kosong = hapus)"));
            props.push(boolp("aktif", "Status aktif baru (opsional)"));
            props.push(alasan());
            wajib.extend(["grup_id", "alasan"]);
        }
        "buat_report_grup" => {
            props.push(angka("grup_id", "ID grup"));
            props.push(alasan());
            wajib.extend(["grup_id", "alasan"]);
        }
        "daftar_usulan_bank" => {
            props.push(angka("sesi_id", "ID sesi latihan"));
            props.push(batasp());
            wajib.push("sesi_id");
        }
        "setujui_usulan_bank" | "tolak_usulan_bank" => {
            props.push(angka("sesi_id", "ID sesi latihan"));
            props.push(angka("usulan_id", "ID usulan bank"));
            props.push(alasan());
            wajib.extend(["sesi_id", "usulan_id", "alasan"]);
        }
        "ubah_pengaturan" => {
            props.push(teks("mode_jalur", "cloud | baileys | campuran (opsional)"));
            props.push(teks("mode_usaha", "satu | multi (opsional)"));
            props.push(teks(
                "nomor_pemilik",
                "Nomor WA pemilik format 62… (opsional; kosong = hapus)",
            ));
            props.push(arr(
                "autoreply_kata_handoff",
                "Kata kunci handoff auto-reply (opsional)",
            ));
            props.push(angka("autoreply_jeda_detik", "Jeda auto-reply dalam detik (opsional)"));
            props.push(alasan());
            wajib.push("alasan");
        }
        "cabut_token_mcp" => {
            props.push(angka("token_id", "ID token MCP statis"));
            props.push(alasan());
            wajib.extend(["token_id", "alasan"]);
        }
        "cabut_klien_oauth" => {
            props.push(angka("klien_id", "ID klien OAuth"));
            props.push(alasan());
            wajib.extend(["klien_id", "alasan"]);
        }
        "kirim_balasan_template" => {
            props.push(angka("percakapan_id", "ID percakapan"));
            props.push(angka("template_id", "ID template"));
            props.push(arr("parameter", "Parameter {{1}}, {{2}}, … (opsional)"));
            props.push(alasan());
            wajib.extend(["percakapan_id", "template_id", "alasan"]);
        }
        _ => return None,
    }
    let mut properties = json!({});
    for (k, v) in props {
        properties[k] = v;
    }
    let mut skema = json!({ "type": "object", "properties": properties });
    if !wajib.is_empty() {
        skema["required"] = json!(wajib);
    }
    Some(skema)
}
