//! Pengetahuan dokumen + mesin sinonim (desain: docs/DESAIN-PENGETAHUAN-
//! SINONIM.md). Modul ini menyediakan: indeks FTS potongan, layanan cari
//! (normalisasi → perluasan sinonim → FTS BM25 terisolasi per usaha →
//! fallback typo), konteks AI berlabel sumber, lingkaran belajar
//! (pertanyaan tak terjawab), dan usulan sinonim AI.

pub mod ekstrak;
pub mod pdf;
pub mod potong;
pub mod proses;
pub mod sinonim;
pub mod tambang;

use std::collections::BTreeMap;

use laravel::model::{create, update};

use crate::models::{
    DokumenPengetahuan, FungsiAi, GrupSinonim, KataKamus, PertanyaanTakTerjawab, PotonganDokumen, ProviderAi, Usaha,
    UsulanSinonim,
};

// ---------- Kamus dasar & grup ----------

/// Semai kamus dasar global (usaha_id NULL) bila belum ada. Idempoten.
pub async fn pastikan_kamus_dasar() {
    let ada = GrupSinonim::query()
        .filter(GrupSinonim::sumber.eq("dasar"))
        .count()
        .await
        .unwrap_or(0);
    if ada > 0 {
        return;
    }
    for (label, kata) in sinonim::KAMUS_DASAR {
        let _ = create!(GrupSinonim {
            usaha_id: None,
            label: *label,
            kata: serde_json::to_string(kata).unwrap_or_else(|_| "[]".to_owned()).as_str(),
            varian_typo: None,
            sumber: "dasar",
            aktif: true,
            dibuat_pada: laravel::now(),
        })
        .await;
    }
}

/// Semua grup aktif yang berlaku untuk usaha: global + milik usaha.
pub async fn semua_grup(usaha_id: u64) -> Vec<GrupSinonim> {
    semua_grup_multi(&[usaha_id]).await
}

/// Semua grup aktif yang berlaku untuk HIMPUNAN usaha (routing gabung
/// multi-usaha): grup global sekali + grup lokal tiap usaha anggota,
/// ter-dedupe per id grup. Perluasan kueri atas himpunan ini membuat
/// sinonim milik usaha mana pun dalam himpunan ikut memperluas
/// pencarian ke semua usaha anggota.
pub async fn semua_grup_multi(usaha_ids: &[u64]) -> Vec<GrupSinonim> {
    pastikan_kamus_dasar().await;
    let global = GrupSinonim::query()
        .filter(GrupSinonim::usaha_id.is_null() & GrupSinonim::aktif.eq(true))
        .get()
        .await
        .unwrap_or_default();
    let mut hasil: Vec<GrupSinonim> = global;
    let mut terlihat: std::collections::BTreeSet<u64> = hasil.iter().map(|g| g.id).collect();
    for usaha_id in usaha_ids {
        let lokal = GrupSinonim::query()
            .filter(GrupSinonim::usaha_id.eq(*usaha_id) & GrupSinonim::aktif.eq(true))
            .get()
            .await
            .unwrap_or_default();
        for g in lokal {
            if terlihat.insert(g.id) {
                hasil.push(g);
            }
        }
    }
    hasil
}

// ---------- Indeks FTS ----------

fn koneksi() -> laravel::Result<laravel::db::AnyConnection> {
    laravel::db::default_connection()
}

/// Masukkan satu potongan ke indeks FTS (rowid = id potongan).
pub async fn indeks_potongan(p: &PotonganDokumen) -> laravel::Result<()> {
    let judul = p.judul_seksi.clone().unwrap_or_default();
    koneksi()?
        .query(
            "INSERT INTO potongan_dokumen_fts (rowid, isi, judul_seksi, usaha_id, dokumen_id, potongan_id) \
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(p.id as i64)
        .bind(sinonim::teks_indeks(&p.isi))
        .bind(sinonim::teks_indeks(&judul))
        .bind(p.usaha_id.to_string())
        .bind(p.dokumen_id.to_string())
        .bind(p.id.to_string())
        .statement()
        .await?;
    Ok(())
}

/// Hapus semua baris FTS milik satu dokumen.
pub async fn hapus_indeks_dokumen(dokumen_id: u64) -> laravel::Result<()> {
    koneksi()?
        .query("DELETE FROM potongan_dokumen_fts WHERE dokumen_id = ?")
        .bind(dokumen_id.to_string())
        .statement()
        .await?;
    Ok(())
}

// ---------- Penyusunan kueri FTS ----------

fn ekspresi_token(token: &str) -> String {
    let varian = sinonim::varian_kata(token);
    match varian.len() {
        0 => token.to_owned(),
        1 => varian[0].clone(),
        _ => format!("({})", varian.join(" OR ")),
    }
}

fn ekspresi_frasa(frasa: &str) -> String {
    sinonim::token_teks(frasa)
        .iter()
        .map(|t| ekspresi_token(t))
        .collect::<Vec<_>>()
        .join(" AND ")
}

/// Bangun ekspresi MATCH dari kueri mentah: urutan token dipindai untuk
/// frasa grup (≤3 kata); tiap konsep grup menjadi OR atas semua anggota
/// grupnya (+ varian typo), token lepas menjadi OR atas variannya; semua
/// konsep digabung AND.
pub fn bangun_ekspresi(grup: &[GrupSinonim], kueri: &str) -> Option<String> {
    let token_mentah = sinonim::token_teks(kueri);
    if token_mentah.is_empty() {
        return None;
    }
    // Peta frasa ternormalisasi → indeks grup.
    let mut peta: BTreeMap<String, usize> = BTreeMap::new();
    for (i, g) in grup.iter().enumerate() {
        for kata in g.daftar_kata() {
            peta.entry(sinonim::frasa(&kata)).or_insert(i);
        }
        for varian in g.daftar_varian() {
            peta.entry(sinonim::frasa(&varian)).or_insert(i);
        }
    }
    // Kanonikalisasi token: token berimbuhan yang salah satu variannya
    // adalah anggota grup satu kata diganti anggota itu ("ongkirnya" →
    // "ongkir"), lalu kata henti/sapaan dibuang agar tidak meng-AND-kan
    // kata tanpa makna ("kak", "ya", "berapa", …).
    let token: Vec<String> = token_mentah
        .iter()
        .map(|t| {
            let f = sinonim::frasa(t);
            if peta.contains_key(&f) {
                return t.clone();
            }
            for v in sinonim::varian_kata(t) {
                if !v.contains(' ') && peta.contains_key(&v) {
                    return v;
                }
            }
            t.clone()
        })
        .filter(|t| !sinonim::kata_henti(&sinonim::frasa(t)))
        .collect();
    if token.is_empty() {
        return None;
    }
    let mut konsep: Vec<String> = Vec::new();
    let mut i = 0;
    while i < token.len() {
        let mut cocok: Option<(usize, usize)> = None; // (indeks grup, panjang frasa)
        for panjang in (1..=3usize).rev() {
            if i + panjang > token.len() {
                continue;
            }
            let frasa = token[i..i + panjang].join(" ");
            if let Some(&gi) = peta.get(&frasa) {
                cocok = Some((gi, panjang));
                break;
            }
        }
        match cocok {
            Some((gi, panjang)) => {
                let g = &grup[gi];
                let mut alternatif: Vec<String> = g.daftar_kata().iter().map(|k| ekspresi_frasa(k)).collect();
                for varian in g.daftar_varian() {
                    alternatif.push(ekspresi_frasa(&varian));
                }
                konsep.push(format!("({})", alternatif.join(" OR ")));
                i += panjang;
            }
            None => {
                konsep.push(ekspresi_token(&token[i]));
                i += 1;
            }
        }
    }
    if konsep.is_empty() {
        None
    } else {
        Some(konsep.join(" AND "))
    }
}

// ---------- Layanan cari ----------

#[derive(Debug, Clone)]
pub struct HasilPotongan {
    pub potongan_id: u64,
    pub dokumen_id: u64,
    /// Usaha pemilik potongan — pada pencarian gabungan multi-usaha,
    /// tiap potongan tetap tahu asalnya untuk grounding.
    pub usaha_id: u64,
    pub nama_dokumen: String,
    pub judul_seksi: Option<String>,
    pub isi: String,
    pub skor: f64,
}

async fn cari_fts(usaha_id: u64, ekspresi: &str, batas: usize) -> Vec<(u64, u64, f64)> {
    let Ok(kon) = koneksi() else { return Vec::new() };
    let baris = kon
        .query(
            "SELECT potongan_id, dokumen_id, bm25(potongan_dokumen_fts) AS skor \
             FROM potongan_dokumen_fts WHERE potongan_dokumen_fts MATCH ? AND usaha_id = ? \
             ORDER BY skor LIMIT ?",
        )
        .bind(ekspresi.to_owned())
        .bind(usaha_id.to_string())
        .bind(batas as i64)
        .select()
        .await
        .unwrap_or_default();
    let mut hasil = Vec::new();
    for b in &baris {
        let (Ok(pid), Ok(did)) = (b.try_get::<String>("potongan_id"), b.try_get::<String>("dokumen_id")) else {
            continue;
        };
        let skor: f64 = b.try_get("skor").unwrap_or(0.0);
        if let (Ok(p), Ok(d)) = (pid.parse::<u64>(), did.parse::<u64>()) {
            hasil.push((p, d, skor));
        }
    }
    hasil
}

async fn hidrasi(usaha_id: u64, mentah: Vec<(u64, u64, f64)>) -> Vec<HasilPotongan> {
    hidrasi_multi(mentah.into_iter().map(|(p, d, s)| (p, d, s, usaha_id)).collect()).await
}

/// Hidrasi hasil FTS gabungan: tiap baris membawa usaha pemiliknya dan
/// isolasi ditegakkan terhadap usaha ITU (bukan satu usaha tetap).
async fn hidrasi_multi(mentah: Vec<(u64, u64, f64, u64)>) -> Vec<HasilPotongan> {
    let mut hasil = Vec::new();
    for (pid, _did, skor, usaha_id) in mentah {
        let potongan = PotonganDokumen::find(pid).await.ok().flatten();
        let Some(p) = potongan else { continue };
        if p.usaha_id != usaha_id {
            continue; // isolasi ditegakkan dua lapis
        }
        let dokumen = DokumenPengetahuan::find(p.dokumen_id).await.ok().flatten();
        let Some(d) = dokumen else { continue };
        if !d.aktif || d.status != "siap" {
            continue;
        }
        hasil.push(HasilPotongan {
            potongan_id: p.id,
            dokumen_id: d.id,
            usaha_id: p.usaha_id,
            nama_dokumen: d.nama.clone(),
            judul_seksi: p.judul_seksi.clone(),
            isi: p.isi.clone(),
            skor,
        });
    }
    hasil
}

/// Koreksi typo terbaik untuk satu token dari kosakata dokumen usaha.
pub async fn koreksi_kandidat(usaha_id: u64, token: &str) -> Option<String> {
    let Some(ambang) = sinonim::ambang_typo(token.chars().count()) else {
        return None;
    };
    let kamus = KataKamus::query()
        .filter(KataKamus::usaha_id.eq(usaha_id))
        .get()
        .await
        .unwrap_or_default();
    let mut terbaik: Option<(usize, i64, String)> = None;
    for k in &kamus {
        if k.kata == token {
            return None; // kata memang ada — bukan typo
        }
        let jarak = sinonim::jarak_edit(token, &k.kata);
        if jarak == 0 || jarak > ambang {
            continue;
        }
        let frek = k.frekuensi_dokumen + k.frekuensi_chat;
        let lebih_baik = match &terbaik {
            None => true,
            Some((j, f, _)) => jarak < *j || (jarak == *j && frek > *f),
        };
        if lebih_baik {
            terbaik = Some((jarak, frek, k.kata.clone()));
        }
    }
    terbaik.map(|(_, _, kata)| kata)
}

/// Saring token kueri: buang token yang tidak dikenal sama sekali oleh
/// usaha ini (bukan anggota grup, tidak ada di kosakata dokumen/chat) —
/// token semacam itu hanya akan meng-AND-kan hasil ke nol ("lama",
/// "jam" pada pertanyaan yang dokumennya memakai kata lain). Mengembalikan
/// kueri tersaring bila ada token yang dibuang.
async fn saring_token(usaha_id: u64, grup: &[GrupSinonim], kueri: &str) -> Option<String> {
    let kamus = KataKamus::query()
        .filter(KataKamus::usaha_id.eq(usaha_id))
        .get()
        .await
        .unwrap_or_default();
    if kamus.is_empty() {
        return None;
    }
    let kosakata: std::collections::HashSet<&str> = kamus.iter().map(|k| k.kata.as_str()).collect();
    let anggota: std::collections::HashSet<String> = grup
        .iter()
        .flat_map(|g| g.daftar_kata().into_iter().chain(g.daftar_varian()))
        .map(|k| sinonim::frasa(&k))
        .collect();
    let token = sinonim::token_teks(kueri);
    let mut terbuang = false;
    let tersaring: Vec<String> = token
        .iter()
        .filter(|t| {
            let f = sinonim::frasa(t);
            let dikenal = anggota.contains(&f)
                || kosakata.contains(f.as_str())
                || sinonim::varian_kata(t).iter().any(|v| kosakata.contains(v.as_str()));
            if !dikenal {
                terbuang = true;
            }
            dikenal
        })
        .cloned()
        .collect();
    if terbuang && !tersaring.is_empty() {
        Some(tersaring.join(" "))
    } else {
        None
    }
}

/// Cari potongan relevan untuk satu usaha. Tangga fallback: ekspresi
/// penuh → buang token asing → koreksi typo fuzzy → cari ulang.
pub async fn cari(usaha_id: u64, kueri: &str, batas: usize) -> Vec<HasilPotongan> {
    let grup = semua_grup(usaha_id).await;
    let Some(ekspresi) = bangun_ekspresi(&grup, kueri) else {
        return Vec::new();
    };
    let mentah = cari_fts(usaha_id, &ekspresi, batas).await;
    if !mentah.is_empty() {
        return hidrasi(usaha_id, mentah).await;
    }
    // Buang token yang tidak dikenal kosakata usaha ini, coba lagi.
    let mut kueri_aktif = kueri.to_owned();
    if let Some(tersaring) = saring_token(usaha_id, &grup, kueri).await {
        if let Some(ekspresi) = bangun_ekspresi(&grup, &tersaring) {
            let mentah = cari_fts(usaha_id, &ekspresi, batas).await;
            if !mentah.is_empty() {
                return hidrasi(usaha_id, mentah).await;
            }
        }
        kueri_aktif = tersaring;
    }
    // Fallback typo.
    let token = sinonim::token_teks(&kueri_aktif);
    let mut berubah = false;
    let mut terkoreksi: Vec<String> = Vec::new();
    for t in &token {
        match koreksi_kandidat(usaha_id, t).await {
            Some(benar) => {
                berubah = true;
                terkoreksi.push(benar);
            }
            None => terkoreksi.push(t.clone()),
        }
    }
    if !berubah {
        return Vec::new();
    }
    let kueri_baru = terkoreksi.join(" ");
    let Some(ekspresi) = bangun_ekspresi(&grup, &kueri_baru) else {
        return Vec::new();
    };
    let mentah = cari_fts(usaha_id, &ekspresi, batas).await;
    hidrasi(usaha_id, mentah).await
}

/// Cari potongan relevan lintas HIMPUNAN usaha (routing gabung
/// multi-usaha, keputusan pemilik 2026-12-05). Lapis 1: ekspresi kueri
/// dibangun dari grup sinonim GABUNGAN (global + semua usaha anggota),
/// FTS dijalankan per usaha (isolasi indeks tetap per usaha), hasil
/// digabung dan diurutkan skor BM25 (lebih kecil = lebih relevan).
/// Lapis 2 (lapis 1 kosong): tangga fallback `cari` per usaha — saring
/// token & koreksi typo memakai kosakata usaha masing-masing — lalu
/// digabung dengan pengurutan yang sama. Himpunan satu usaha
/// didelegasikan persis ke `cari` (perilaku lama tidak berubah).
pub async fn cari_multi(usaha_ids: &[u64], kueri: &str, batas: usize) -> Vec<HasilPotongan> {
    match usaha_ids {
        [] => return Vec::new(),
        [satu] => return cari(*satu, kueri, batas).await,
        _ => {}
    }
    let grup = semua_grup_multi(usaha_ids).await;
    if let Some(ekspresi) = bangun_ekspresi(&grup, kueri) {
        let mut mentah: Vec<(u64, u64, f64, u64)> = Vec::new();
        for uid in usaha_ids {
            for (p, d, s) in cari_fts(*uid, &ekspresi, batas).await {
                mentah.push((p, d, s, *uid));
            }
        }
        if !mentah.is_empty() {
            mentah.sort_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));
            mentah.truncate(batas);
            return hidrasi_multi(mentah).await;
        }
    }
    let mut hasil: Vec<HasilPotongan> = Vec::new();
    for uid in usaha_ids {
        hasil.extend(cari(*uid, kueri, batas).await);
    }
    hasil.sort_by(|a, b| a.skor.partial_cmp(&b.skor).unwrap_or(std::cmp::Ordering::Equal));
    hasil.truncate(batas);
    hasil
}

/// Konteks dokumen gabungan untuk prompt AI: label sumber menyebut
/// dokumen DAN usaha pemiliknya, agar AI (dan pemilik yang membaca
/// log) tahu tiap rujukan berasal dari usaha mana.
pub async fn konteks_multi(usaha_ids: &[u64], kueri: &str) -> Option<String> {
    let hasil = cari_multi(usaha_ids, kueri, 6).await;
    if hasil.is_empty() {
        return None;
    }
    let mut nama_usaha: BTreeMap<u64, String> = BTreeMap::new();
    for h in &hasil {
        if !nama_usaha.contains_key(&h.usaha_id) {
            let nama = Usaha::find(h.usaha_id)
                .await
                .ok()
                .flatten()
                .map(|u| u.nama)
                .unwrap_or_default();
            nama_usaha.insert(h.usaha_id, nama);
        }
    }
    let mut teks = String::new();
    for h in &hasil {
        let seksi = h.judul_seksi.as_deref().unwrap_or("-");
        let usaha = nama_usaha.get(&h.usaha_id).map(String::as_str).unwrap_or("");
        let blok = format!(
            "[Sumber: {} — usaha: {} — seksi: {}]\n{}\n\n",
            h.nama_dokumen, usaha, seksi, h.isi
        );
        if teks.chars().count() + blok.chars().count() > 16_000 {
            break;
        }
        teks.push_str(&blok);
    }
    if teks.trim().is_empty() {
        None
    } else {
        Some(teks.trim_end().to_owned())
    }
}

/// Konteks dokumen berlabel sumber untuk prompt AI (±4.000 token ≈
/// 16.000 karakter). None bila tidak ada potongan yang cocok.
pub async fn konteks(usaha_id: u64, kueri: &str) -> Option<String> {
    let hasil = cari(usaha_id, kueri, 6).await;
    if hasil.is_empty() {
        return None;
    }
    let mut teks = String::new();
    for h in &hasil {
        let seksi = h.judul_seksi.as_deref().unwrap_or("-");
        let blok = format!("[Sumber: {} — seksi: {}]\n{}\n\n", h.nama_dokumen, seksi, h.isi);
        if teks.chars().count() + blok.chars().count() > 16_000 {
            break;
        }
        teks.push_str(&blok);
    }
    if teks.trim().is_empty() {
        None
    } else {
        Some(teks.trim_end().to_owned())
    }
}

// ---------- Lingkaran belajar ----------

/// Catat pertanyaan yang tidak menemukan dokumen (agregasi per teks
/// ternormalisasi). Best-effort — kegagalan tidak mengganggu pemanggil.
pub async fn catat_tak_terjawab(usaha_id: u64, teks: &str, sumber: &str) {
    let teks = teks.trim();
    if teks.is_empty() || teks.chars().count() > 500 {
        return;
    }
    let kunci = crate::bank::normalisasi(teks);
    if kunci.is_empty() {
        return;
    }
    let ada = PertanyaanTakTerjawab::query()
        .filter(
            PertanyaanTakTerjawab::usaha_id.eq(usaha_id)
                & PertanyaanTakTerjawab::kunci.eq(kunci.as_str())
                & PertanyaanTakTerjawab::status.eq("baru"),
        )
        .first()
        .await
        .ok()
        .flatten();
    if let Some(mut baris) = ada {
        let n = baris.jumlah_kejadian + 1;
        let _ = update!(baris { jumlah_kejadian: n }).await;
        return;
    }
    // Saran typo: token pertama yang punya koreksi dekat di kosakata.
    let mut saran: Option<String> = None;
    for token in sinonim::token_teks(teks) {
        if let Some(benar) = koreksi_kandidat(usaha_id, &token).await {
            saran = Some(format!("{token}→{benar}"));
            break;
        }
    }
    let _ = create!(PertanyaanTakTerjawab {
        usaha_id: usaha_id,
        teks: teks,
        kunci: kunci.as_str(),
        sumber: sumber,
        jumlah_kejadian: 1,
        status: "baru",
        saran_typo: saran.as_deref(),
        dibuat_pada: laravel::now(),
    })
    .await;
}

// ---------- Kandidat & usulan AI ----------

#[derive(Debug, Clone)]
pub struct KandidatSinonim {
    pub kata: String,
    pub sumber: &'static str, // dasar | usaha | dokumen | ai
}

/// Kandidat sinonim lokal untuk satu kata/frasa: anggota grup yang sudah
/// ada (dasar/usaha) + kata tetangga satu potongan di dokumen usaha.
pub async fn kandidat_lokal(usaha_id: u64, kata: &str) -> Vec<KandidatSinonim> {
    let grup = semua_grup(usaha_id).await;
    let frasa_kata = sinonim::frasa(kata);
    let mut hasil: Vec<KandidatSinonim> = Vec::new();
    let mut sudah: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for g in &grup {
        let anggota: Vec<String> = g.daftar_kata();
        if anggota.iter().any(|a| sinonim::frasa(a) == frasa_kata) {
            for a in &anggota {
                let f = sinonim::frasa(a);
                if f != frasa_kata && sudah.insert(f) {
                    hasil.push(KandidatSinonim {
                        kata: a.clone(),
                        sumber: if g.usaha_id.is_none() { "dasar" } else { "usaha" },
                    });
                }
            }
        }
    }
    // Tetangga dokumen: kata bermakna yang muncul satu potongan dengan kata ini.
    let token_pertama = sinonim::token_teks(kata).into_iter().next().unwrap_or_default();
    if !token_pertama.is_empty() {
        let potongan = PotonganDokumen::query()
            .filter(PotonganDokumen::usaha_id.eq(usaha_id))
            .get()
            .await
            .unwrap_or_default();
        let mut frek: BTreeMap<String, i64> = BTreeMap::new();
        for p in &potongan {
            let token_p: Vec<String> = crate::bank::normalisasi(&p.isi)
                .split(' ')
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect();
            if !token_p
                .iter()
                .any(|t| sinonim::varian_kata(t).contains(&token_pertama) || *t == token_pertama)
            {
                continue;
            }
            for t in &token_p {
                if t.chars().count() >= 3 && !sinonim::kata_henti(t) && *t != token_pertama {
                    *frek.entry(t.clone()).or_default() += 1;
                }
            }
        }
        let mut urut: Vec<(String, i64)> = frek.into_iter().collect();
        urut.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        for (kata_tetangga, _) in urut.into_iter().take(10) {
            if sudah.insert(kata_tetangga.clone()) {
                hasil.push(KandidatSinonim {
                    kata: kata_tetangga,
                    sumber: "dokumen",
                });
            }
        }
    }
    hasil
}

/// Resolusi (provider, model) fungsi AI; Err = pesan siap tampil.
pub async fn fungsi_provider(nama: &str, usaha_id: u64) -> Result<(ProviderAi, String), String> {
    let fungsi = FungsiAi::untuk(nama, Some(usaha_id)).await.ok().flatten();
    let (Some(provider_id), Some(model)) = (
        fungsi.as_ref().and_then(|f| f.provider_ai_id),
        fungsi
            .as_ref()
            .and_then(|f| f.model.clone().filter(|m| !m.trim().is_empty())),
    ) else {
        return Err(format!("fungsi {nama} belum diatur"));
    };
    match ProviderAi::untuk_usaha(provider_id, Some(usaha_id)).await {
        Ok(Some(p)) => Ok((p, model)),
        _ => Err(format!("provider fungsi {nama} tidak ditemukan")),
    }
}

/// Parse daftar grup sinonim dari keluaran AI (defensif, pola parse_juri).
pub fn parse_usulan_ai(teks: &str) -> Vec<(String, Vec<String>)> {
    let mulai = teks.find('[').unwrap_or(usize::MAX);
    let akhir = teks.rfind(']');
    let (Some(mulai), Some(akhir)) = (if mulai == usize::MAX { None } else { Some(mulai) }, akhir) else {
        return Vec::new();
    };
    if akhir <= mulai {
        return Vec::new();
    }
    let nilai: serde_json::Value = match serde_json::from_str(&teks[mulai..=akhir]) {
        Ok(v) => v,
        Err(_) => return Vec::new(),
    };
    let Some(arr) = nilai.as_array() else { return Vec::new() };
    arr.iter()
        .filter_map(|u| {
            let label = u["label"].as_str()?.trim().to_owned();
            let kata: Vec<String> = u["kata"]
                .as_array()?
                .iter()
                .filter_map(|k| k.as_str().map(str::trim).map(str::to_owned))
                .filter(|k| !k.is_empty())
                .collect();
            if label.is_empty() || kata.len() < 2 {
                return None;
            }
            Some((label, kata))
        })
        .collect()
}

/// Kategori kandidat sinonim AI — urutan prioritas saat digabung rata.
const KATEGORI_SINONIM_AI: [&str; 6] = ["inti", "formal", "chat", "singkatan", "terkait", "ejaan"];

/// Parse kandidat sinonim dari keluaran AI (defensif). Bentuk utama:
/// objek JSON berkelompok per kategori; bentuk cadangan: array string
/// polos. Teks pengantar/penutup dan pagar kode ditoleransi. Hasil
/// ter-dedupe case-insensitive, kata asal sendiri dibuang, maksimal 20.
pub fn parse_kandidat_ai(teks: &str, kata_asal: &str) -> Vec<String> {
    let bersih = teks.replace("```json", " ").replace("```", " ");
    let mut mentah: Vec<String> = Vec::new();
    // Bentuk objek berkelompok: ambil dari kurung kurawal pertama–terakhir.
    if let (Some(m), Some(a)) = (bersih.find('{'), bersih.rfind('}')) {
        if a > m {
            if let Ok(obj) = serde_json::from_str::<serde_json::Value>(&bersih[m..=a]) {
                if obj.is_object() {
                    for kategori in KATEGORI_SINONIM_AI {
                        if let Some(arr) = obj[kategori].as_array() {
                            for k in arr {
                                if let Some(s) = k.as_str() {
                                    mentah.push(s.to_owned());
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    // Bentuk cadangan: array string (atau objek berkunci "kata").
    if mentah.is_empty() {
        if let (Some(m), Some(a)) = (bersih.find('['), bersih.rfind(']')) {
            if a > m {
                if let Ok(arr) = serde_json::from_str::<serde_json::Value>(&bersih[m..=a]) {
                    if let Some(items) = arr.as_array() {
                        for k in items {
                            match k.as_str() {
                                Some(s) => mentah.push(s.to_owned()),
                                None => {
                                    if let Some(s) = k["kata"].as_str() {
                                        mentah.push(s.to_owned());
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let asal = sinonim::frasa(kata_asal);
    let mut hasil: Vec<String> = Vec::new();
    let mut sudah: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for k in mentah {
        let k = k.trim().trim_matches(|c| c == '"' || c == ',').trim().to_owned();
        if k.is_empty() || k.chars().count() > 60 {
            continue;
        }
        let f = sinonim::frasa(&k);
        if f == asal || !sudah.insert(f) {
            continue;
        }
        hasil.push(k);
        if hasil.len() >= 20 {
            break;
        }
    }
    hasil
}

/// Kandidat sinonim dari AI untuk satu kata (fungsi `sinonim`).
/// Prompt meminta himpunan kaya (±10–15 kandidat) berkelompok, dan
/// konteks usaha (nama, gaya bahasa, kosakata dokumen teratas, grup
/// yang sudah ada) disertakan agar kandidat cocok bidang usaha dan
/// tidak mengulang yang sudah ada di kamus.
pub async fn kandidat_ai(usaha_id: u64, kata: &str) -> Result<Vec<String>, String> {
    let (provider, model) = fungsi_provider("sinonim", usaha_id).await?;
    crate::kuota::pakai_ai(usaha_id, &provider).await?;
    let usaha = Usaha::find(usaha_id).await.ok().flatten();
    let nama_usaha = usaha.as_ref().map(|u| u.nama.clone()).unwrap_or_default();
    let gaya = usaha
        .as_ref()
        .and_then(|u| u.gaya_bahasa.clone())
        .filter(|g| !g.trim().is_empty())
        .unwrap_or_else(|| "-".to_owned());
    // Kosakata dokumen/chat teratas usaha ini — jangkar bidang usaha.
    let mut kamus = KataKamus::query()
        .filter(KataKamus::usaha_id.eq(usaha_id))
        .get()
        .await
        .unwrap_or_default();
    kamus.sort_by(|a, b| {
        (b.frekuensi_dokumen + b.frekuensi_chat)
            .cmp(&(a.frekuensi_dokumen + a.frekuensi_chat))
            .then(a.kata.cmp(&b.kata))
    });
    let kosakata: Vec<String> = kamus.iter().take(40).map(|k| k.kata.clone()).collect();
    // Yang sudah ada di kamus lokal tidak perlu diusulkan ulang.
    let lokal = kandidat_lokal(usaha_id, kata).await;
    let sudah_ada: Vec<String> = lokal.iter().map(|k| k.kata.clone()).collect();
    let sistem = "Kamu ahli leksikon Bahasa Indonesia untuk customer service dan perdagangan. \
        Tugasmu: berikan himpunan sinonim yang KAYA untuk kata/frasa yang diberikan, dikelompokkan. \
        Balas HANYA objek JSON dengan kunci persis: \
        {\"inti\": [...], \"formal\": [...], \"chat\": [...], \"singkatan\": [...], \"terkait\": [...], \"ejaan\": [...]}. \
        Arti kunci: inti = sinonim inti yang benar-benar setara makna; formal = istilah baku/resmi; \
        chat = ungkapan sehari-hari dan bahasa chat pelanggan Indonesia; singkatan = singkatan atau \
        akronim yang umum dipakai; terkait = istilah dagang/bidang usaha yang berkaitan erat dan sering \
        dipakai bergantian oleh pelanggan; ejaan = varian ejaan yang lazim (termasuk ejaan tidak baku \
        yang sering muncul). Target TOTAL 10-15 kandidat unik (inti 3-5, kategori lain 1-4 bila memang ada). \
        Jangan mengarang kategori yang kosong — kunci boleh berisi array kosong. Tanpa duplikat, \
        tanpa penjelasan, tanpa teks di luar JSON."
        .to_owned();
    let user = format!(
        "Usaha: {nama_usaha}\nGaya bahasa usaha: {gaya}\nKata/frasa: {kata}\n\
         Kosakata khas usaha ini (dari dokumen & chat): {}\n\
         Sudah ada di kamus (JANGAN diulang): {}\n\
         Berikan kandidat sinonim yang kaya untuk \"{kata}\" sesuai konteks usaha di atas.",
        if kosakata.is_empty() {
            "-".to_owned()
        } else {
            kosakata.join(", ")
        },
        if sudah_ada.is_empty() {
            "-".to_owned()
        } else {
            sudah_ada.join(", ")
        },
    );
    let teks = crate::ai::pemanggil::panggil_fungsi("sinonim", &provider, &model, &sistem, &user)
        .await
        .map_err(|e| format!("AI gagal: {}", e.pesan))?;
    Ok(parse_kandidat_ai(&teks, kata))
}

/// Sapu dokumen: AI mengusulkan grup sinonim dari kosakata dokumen usaha
/// yang belum punya grup. Semua hasil masuk antrean usulan (sumber
/// `ai_sapu`) — tidak pernah langsung jadi kamus.
pub async fn usulan_ai_sapu(usaha_id: u64) -> Result<usize, String> {
    let (provider, model) = fungsi_provider("sinonim", usaha_id).await?;
    crate::kuota::pakai_ai(usaha_id, &provider).await?;
    let usaha = Usaha::find(usaha_id)
        .await
        .ok()
        .flatten()
        .ok_or_else(|| "usaha tidak ditemukan".to_owned())?;
    let kamus = KataKamus::query()
        .filter(KataKamus::usaha_id.eq(usaha_id) & KataKamus::punya_grup.eq(false))
        .order_by(KataKamus::frekuensi_dokumen.desc())
        .limit(60)
        .get()
        .await
        .unwrap_or_default();
    if kamus.is_empty() {
        return Err("belum ada kosakata dokumen yang bisa disapu — unggah dokumen dulu".to_owned());
    }
    let grup_ada = semua_grup(usaha_id).await;
    let label_ada: Vec<String> = grup_ada.iter().map(|g| g.label.clone()).collect();
    let sistem = "Kamu membantu menyusun kamus sinonim customer service Indonesia dari kosakata dokumen usaha. \
        Balas HANYA JSON array objek: [{\"label\": \"<kata utama>\", \"kata\": [\"<setara>\", ...]}]. \
        Hanya usulkan grup yang benar-benar setara makna (minimal 2 kata per grup), termasuk varian bahasa chat. \
        Jangan mengulang grup yang sudah ada. Tanpa penjelasan."
        .to_owned();
    let user = format!(
        "Usaha: {}\nGrup yang sudah ada: {}\nKosakata dokumen (belum punya grup): {}\nUsulkan grup sinonim untuk kosakata di atas.",
        usaha.nama,
        label_ada.join(", "),
        kamus.iter().map(|k| k.kata.clone()).collect::<Vec<_>>().join(", ")
    );
    let teks = crate::ai::pemanggil::panggil_fungsi("sinonim", &provider, &model, &sistem, &user)
        .await
        .map_err(|e| format!("AI gagal: {}", e.pesan))?;
    let usulan = parse_usulan_ai(&teks);
    let mut dibuat = 0usize;
    for (label, kata) in &usulan {
        let kata_json = serde_json::to_string(kata).unwrap_or_else(|_| "[]".to_owned());
        if create!(UsulanSinonim {
            usaha_id: usaha_id,
            label: label.as_str(),
            kata: kata_json.as_str(),
            sumber: "ai_sapu",
            sesi_id: None,
            status: "menunggu",
            dibuat_pada: laravel::now(),
        })
        .await
        .is_ok()
        {
            dibuat += 1;
        }
    }
    Ok(dibuat)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grup(label: &str, kata: &[&str]) -> GrupSinonim {
        GrupSinonim {
            id: 0,
            usaha_id: None,
            label: label.to_owned(),
            kata: serde_json::to_string(kata).unwrap(),
            varian_typo: None,
            sumber: "dasar".to_owned(),
            aktif: true,
            dibuat_pada: laravel::time::Timestamp::from_second(0).unwrap(),
            created_at: laravel::time::Timestamp::from_second(0).unwrap(),
            updated_at: laravel::time::Timestamp::from_second(0).unwrap(),
            __connection: Default::default(),
        }
    }

    #[test]
    fn ekspresi_sinonim_dan_varian() {
        let grup = vec![grup("ongkir", &["ongkir", "biaya pengiriman"])];
        let e = bangun_ekspresi(&grup, "berapa ongkir ke kota").unwrap();
        // Konsep ongkir harus memuat alternatif frasa biaya pengiriman.
        assert!(e.contains("biaya"), "{e}");
        assert!(e.contains("pengiriman"), "{e}");
        assert!(e.contains(" OR "), "{e}");
        assert!(e.contains(" AND "), "{e}");
    }

    #[test]
    fn ekspresi_kueri_kosong() {
        assert!(bangun_ekspresi(&[], "   ").is_none());
        assert!(bangun_ekspresi(&[], "harga").is_some());
    }

    #[test]
    fn parse_kandidat_kaya_berkelompok() {
        // Keluaran "cerewet": prosa + pagar kode + objek berkelompok,
        // ada duplikat lintas kategori dan kata asal sendiri.
        let teks = "Berikut kandidatnya:\n```json\n{\"inti\": [\"biaya pengiriman\", \"ongkos kirim\", \"Ongkir\"], \
            \"formal\": [\"tarif pengiriman\"], \"chat\": [\"Ongkos Kirim\", \"ongkirnya\"], \"singkatan\": [], \
            \"terkait\": [\"biaya kirim\", \"jasa ekspedisi\"], \"ejaan\": [\"ongkir\"]}\n```\nSemoga membantu!";
        let v = parse_kandidat_ai(teks, "ongkir");
        // "ongkir" (kata asal + duplikat ejaan) dibuang; "biaya kirim"
        // hanya muncul sekali; urutan mengikuti prioritas kategori.
        assert_eq!(
            v,
            vec![
                "biaya pengiriman",
                "ongkos kirim",
                "tarif pengiriman",
                "ongkirnya",
                "biaya kirim",
                "jasa ekspedisi"
            ]
        );
    }

    #[test]
    fn parse_kandidat_cadangan_array_dan_kekacauan() {
        let v = parse_kandidat_ai("hasilnya: [\"stok\", \"persediaan\", \"Stok\"] ya", "stok");
        assert_eq!(v, vec!["persediaan"]);
        assert!(parse_kandidat_ai("tidak ada json sama sekali", "stok").is_empty());
        assert!(parse_kandidat_ai("", "stok").is_empty());
    }

    #[test]
    fn parse_usulan_defensif() {
        let v = parse_usulan_ai(
            "ini dia: [{\"label\": \"ongkir\", \"kata\": [\"ongkir\", \"biaya kirim\"]}, {\"label\": \"x\", \"kata\": [\"satu\"]}]",
        );
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].0, "ongkir");
        assert!(parse_usulan_ai("bukan json").is_empty());
    }
}
