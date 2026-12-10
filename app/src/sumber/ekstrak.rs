//! Ekstrak Sumber Data dari Dokumen: AI membaca potongan dokumen `siap`
//! dan mengusulkan fakta atomik (kunci → nilai) ke antrean
//! `usulan_sumber_data`. Tidak ada fakta yang resmi tanpa persetujuan
//! pemilik. Kutipan sumber diverifikasi verbatim (sesudah normalisasi
//! spasi) terhadap teks dokumen — kutipan yang tidak ditemukan tetap
//! masuk antrean tetapi ditandai `kutipan_valid = false`.
//!
//! Fakta resmi tinggal di `fakta_sumber_data`, di bawah satu sumber_data
//! internal per usaha (jenis `dokumen`), dan diatasi lewat mekanisme
//! placeholder yang sama (`super::ambil_nilai`).

use laravel::model::{create, update};

use crate::models::{DokumenPengetahuan, FaktaSumberData, PotonganDokumen, ProviderAi, SumberData, UsulanSumberData};

/// Anggaran karakter teks dokumen per panggilan AI.
const ANGGARAN_BATCH: usize = 12_000;

pub const JENIS_DOKUMEN: &str = "dokumen";
pub const NAMA_SUMBER_INTERNAL: &str = "Fakta dari Dokumen";

/// Runtun spasi (termasuk baris baru) → satu spasi; trim.
pub fn normalisasi_spasi(teks: &str) -> String {
    teks.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Slug kunci placeholder: huruf kecil, non-alfanumerik → `_`.
pub fn slug_kunci(mentah: &str) -> String {
    let mut out = String::new();
    let mut garis_terakhir = true;
    for c in mentah.trim().to_lowercase().chars() {
        if c.is_alphanumeric() {
            out.push(c);
            garis_terakhir = false;
        } else if !garis_terakhir {
            out.push('_');
            garis_terakhir = true;
        }
    }
    out.trim_matches('_').to_owned()
}

/// Sumber internal jenis `dokumen` milik usaha (dibuat sekali, dipakai
/// ulang). Semua fakta resmi usaha menempel di sumber ini.
pub async fn sumber_internal(usaha_id: u64) -> laravel::Result<SumberData> {
    let ada = SumberData::query()
        .filter(SumberData::usaha_id.eq(usaha_id) & SumberData::jenis.eq(JENIS_DOKUMEN))
        .first()
        .await?;
    if let Some(s) = ada {
        return Ok(s);
    }
    create!(SumberData {
        usaha_id: usaha_id,
        nama: NAMA_SUMBER_INTERNAL,
        jenis: JENIS_DOKUMEN,
        url: "-",
        token: None,
        aktif: true,
        dibuat_pada: laravel::now(),
    })
    .await
}

/// Nilai fakta resmi untuk satu kunci dari sumber internal. Dipanggil
/// `super::ambil_nilai` untuk sumber berjenis `dokumen`.
pub async fn nilai_fakta(sumber: &SumberData, kunci: &str) -> Option<String> {
    FaktaSumberData::query()
        .filter(
            FaktaSumberData::sumber_data_id.eq(sumber.id)
                & FaktaSumberData::kunci.eq(kunci)
                & FaktaSumberData::aktif.eq(true),
        )
        .first()
        .await
        .ok()
        .flatten()
        .map(|f| f.nilai)
}

#[derive(Debug, Clone)]
pub struct EntriEkstrak {
    pub kunci: String,
    pub label: String,
    pub nilai: String,
    pub kutipan_sumber: String,
    pub potongan_id: Option<u64>,
    pub kutipan_valid: bool,
}

/// Nilai JSON → teks: string apa adanya; angka/bool diformat; selain
/// itu None. Model kecil kerap mengirim nilai numerik tanpa tanda kutip.
fn nilai_ke_teks(v: &serde_json::Value) -> Option<String> {
    match v {
        serde_json::Value::String(s) => Some(s.trim().to_owned()),
        serde_json::Value::Number(n) => Some(n.to_string()),
        serde_json::Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn entri_dari_objek(u: &serde_json::Value) -> Option<(String, String, String, String)> {
    let kunci = nilai_ke_teks(&u["kunci"])?.trim().to_owned();
    let label = nilai_ke_teks(&u["label"]).unwrap_or_default().trim().to_owned();
    let nilai = nilai_ke_teks(&u["nilai"])?.trim().to_owned();
    let kutipan = nilai_ke_teks(&u["kutipan_sumber"])?.trim().to_owned();
    if kunci.is_empty() || nilai.is_empty() || kutipan.is_empty() {
        return None;
    }
    Some((kunci, label, nilai, kutipan))
}

/// Parse array entri dari keluaran AI (defensif, pola parse_juri).
/// Bila array utuh tidak lolos parse — kasus nyata: keluaran terpotong
/// batas token provider di tengah objek — selamatkan objek-objek yang
/// sudah lengkap dengan memindai kurung kurawal seimbang.
pub fn parse_entri(teks: &str) -> Vec<(String, String, String, String)> {
    let bersih = teks.replace("```json", " ").replace("```", " ");
    if let (Some(m), Some(a)) = (bersih.find('['), bersih.rfind(']')) {
        if a > m {
            if let Ok(nilai) = serde_json::from_str::<serde_json::Value>(&bersih[m..=a]) {
                if let Some(arr) = nilai.as_array() {
                    return arr.iter().filter_map(entri_dari_objek).collect();
                }
            }
        }
    }
    // Penyelamatan: pindai objek {...} seimbang satu per satu.
    let mut hasil = Vec::new();
    let b = bersih.as_bytes();
    let mut i = 0usize;
    while i < b.len() {
        if b[i] != b'{' {
            i += 1;
            continue;
        }
        let mut kedalaman = 0i32;
        let mut dalam_teks = false;
        let mut lolos = false;
        let mut j = i;
        while j < b.len() {
            match b[j] {
                b'\\' if dalam_teks => {
                    j += 1;
                }
                b'"' => dalam_teks = !dalam_teks,
                b'{' if !dalam_teks => kedalaman += 1,
                b'}' if !dalam_teks => {
                    kedalaman -= 1;
                    if kedalaman == 0 {
                        lolos = true;
                        break;
                    }
                }
                _ => {}
            }
            j += 1;
        }
        if lolos {
            if let Ok(obj) = serde_json::from_str::<serde_json::Value>(&bersih[i..=j]) {
                if let Some(e) = entri_dari_objek(&obj) {
                    hasil.push(e);
                }
            }
            i = j + 1;
        } else {
            break; // objek terakhir terpotong — berhenti.
        }
    }
    hasil
}

/// Bentuk "remasan" teks untuk pencocokan kabur: hanya karakter
/// alfanumerik huruf kecil, berurutan. Mengembalikan remasan + peta
/// posisi byte asal tiap karakter remasan di teks asli.
fn remasan(teks: &str) -> (String, Vec<usize>) {
    let mut hasil = String::new();
    let mut peta = Vec::new();
    for (idx, c) in teks.char_indices() {
        if c.is_alphanumeric() {
            for lc in c.to_lowercase() {
                hasil.push(lc);
                peta.push(idx);
            }
        }
    }
    (hasil, peta)
}

/// Perbaiki kutipan yang nyaris verbatim: cari remasan kutipan sebagai
/// substring remasan dokumen. Kebal beda spasi/tanda baca yang lazim
/// di teks hasil ekstrak PDF ("19.00–21.00" vs "19.00– 21. 00",
/// tanda titik yang berpindah, dst.) tetapi tetap ketat soal isi kata
/// — kutipan karangan tidak akan ketemu. Mengembalikan potongan PERSIS
/// dari dokumen (verbatim) bila ketemu, agar kutipan tersimpan adalah
/// kutipan asli dokumen, bukan karangan model.
pub fn perbaiki_kutipan(kutipan: &str, teks_dokumen: &str) -> Option<String> {
    let (remas_kutipan, _) = remasan(kutipan);
    if remas_kutipan.chars().count() < 12 {
        return None; // terlalu pendek — rawan positif palsu.
    }
    let (remas_dok, peta) = remasan(teks_dokumen);
    let posisi = remas_dok.find(&remas_kutipan)?;
    // Indeks karakter (bukan byte) di remasan dokumen.
    let idx_awal = remas_dok[..posisi].chars().count();
    let idx_akhir = idx_awal + remas_kutipan.chars().count() - 1;
    let dari = *peta.get(idx_awal)?;
    let sampai_karakter = *peta.get(idx_akhir)?;
    let sampai = teks_dokumen[sampai_karakter..]
        .char_indices()
        .next()
        .map(|(_, c)| sampai_karakter + c.len_utf8())
        .unwrap_or(teks_dokumen.len());
    Some(teks_dokumen[dari..sampai].to_owned())
}

/// Nilai "fakta" yang sebenarnya pengakuan kosong dari model — bukan
/// fakta, tidak boleh masuk antrean.
fn nilai_kosong(nilai: &str) -> bool {
    let n = nilai.trim().to_lowercase();
    n.is_empty()
        || n == "-"
        || n == "n/a"
        || n.contains("tidak disebutkan")
        || n.contains("tidak tercantum")
        || n.contains("tidak ada informasi")
}

const SISTEM: &str = "Kamu mengekstrak fakta atomik dari dokumen usaha untuk dijadikan sumber data \
    (nilai placeholder). Balas HANYA JSON array objek: \
    [{\"kunci\": \"<snake_case>\", \"label\": \"<nama tampil>\", \"nilai\": \"<fakta singkat>\", \
    \"kutipan_sumber\": \"<kutipan PERSIS dari dokumen>\"}]. Aturan ketat: \
    (1) kutipan_sumber HARUS salinan persis dari teks dokumen (jangan diubah, diringkas, atau \
    diterjemahkan) dan PENDEK saja — satu klausa/kalimat pendek (maks ±25 kata) yang memuat faktanya; \
    (2) nilai adalah fakta singkat yang tercantum di kutipan itu (tanggal, hari, jam, lokasi, kuota, \
    harga, nama, nomor kontak) — salin angka/tanggal persis seperti tertulis; \
    (3) kunci snake_case huruf kecil yang menggambarkan faktanya; \
    (4) LEWATI fakta yang tidak tertulis di dokumen — JANGAN membuat entri bernilai \"tidak \
    disebutkan\" atau sejenisnya; (5) satu entri per fakta, jangan menggabung beberapa fakta dalam \
    satu nilai. Tanpa penjelasan, tanpa pagar kode, hanya JSON array.";

async fn panggil_batch(
    provider: &ProviderAi,
    model: &str,
    fokus: Option<&str>,
    teks_batch: &str,
) -> Result<Vec<(String, String, String, String)>, String> {
    let fokus_teks = fokus.map(str::trim).filter(|s| !s.is_empty()).unwrap_or(
        "ambil semua fakta spesifik: tanggal, hari, jam, lokasi, kuota/kapasitas, harga, nama, dan nomor kontak",
    );
    let user = format!("Fokus ekstraksi dari pemilik: {fokus_teks}\n\nTeks dokumen:\n{teks_batch}");
    let teks = crate::ai::pemanggil::panggil_fungsi("ekstrak", provider, model, SISTEM, &user)
        .await
        .map_err(|e| format!("AI gagal: {}", e.pesan))?;
    let entri = parse_entri(&teks);
    if !entri.is_empty() {
        return Ok(entri);
    }
    // Satu kali ulangan dengan perintah lebih tegas & hemat: keluaran
    // kosong/tidak lolos parse kerap karena model menjawab bertele-tele
    // atau terpotong; minta entri lebih sedikit dan kutipan lebih pendek.
    let sistem2 = format!(
        "{SISTEM} PERHATIKAN: jawaban sebelumnya tidak valid. Balas ULANG hanya JSON array, \
         maksimal 8 entri terpenting, kutipan_sumber sangat pendek (satu klausa)."
    );
    let teks2 = crate::ai::pemanggil::panggil_fungsi("ekstrak", provider, model, &sistem2, &user)
        .await
        .map_err(|e| format!("AI gagal: {}", e.pesan))?;
    Ok(parse_entri(&teks2))
}

/// Pemeriksaan awal ekstraksi (dokumen ada, status `siap`, fungsi
/// `ekstrak` sudah dipasangkan) — dipakai handler HTTP agar pemilik
/// langsung menerima 422 yang jujur, sebelum pekerjaan antrean
/// dijadwalkan. Err = pesan siap tampil.
pub async fn pastikan_bisa_ekstrak(dokumen_id: u64) -> Result<DokumenPengetahuan, String> {
    let dokumen = DokumenPengetahuan::find(dokumen_id)
        .await
        .ok()
        .flatten()
        .ok_or_else(|| "dokumen tidak ditemukan".to_owned())?;
    if dokumen.status != "siap" {
        return Err(format!(
            "dokumen belum siap diekstrak (status: {}) — tunggu pemrosesan selesai",
            dokumen.status
        ));
    }
    crate::pengetahuan::fungsi_provider("ekstrak", dokumen.usaha_id).await.map_err(|e| {
        if e.contains("belum diatur") {
            "fungsi ekstrak belum dipasangkan provider — atur dulu di Pengaturan AI".to_owned()
        } else {
            e
        }
    })?;
    Ok(dokumen)
}

/// Job antrean ekstraksi: pekerjaan AI yang sesungguhnya berjalan di
/// worker, BUKAN di request HTTP — panggilan model besar gampang
/// menembus batas 30 detik middleware (terbukti live 2026-12-05:
/// request sinkron selalu 503 TimedOut untuk dokumen 16 potongan).
#[derive(laravel::queue::Queueable)]
pub struct EkstrakSumberData {
    pub dokumen_id: u64,
    pub fokus: Option<String>,
}

#[laravel::queue::job]
impl EkstrakSumberData {
    pub async fn handle(self) -> laravel::Result<()> {
        match ekstrak_dokumen(self.dokumen_id, self.fokus.as_deref()).await {
            Ok(n) => tracing::info!("ekstrak dokumen {} selesai: {n} usulan", self.dokumen_id),
            Err(e) => {
                tracing::warn!("ekstrak dokumen {} gagal: {e}", self.dokumen_id);
                let usaha_id = crate::models::DokumenPengetahuan::find(self.dokumen_id)
                    .await
                    .ok()
                    .flatten()
                    .map(|d| d.usaha_id);
                crate::log_error::catat(
                    crate::log_error::ERROR,
                    crate::log_error::EKSTRAK,
                    &format!("Ekstrak sumber data dokumen {} gagal: {e}", self.dokumen_id),
                    Some(serde_json::json!({ "dokumen_id": self.dokumen_id, "alasan": e })),
                    usaha_id,
                    None,
                )
                .await;
            }
        }
        Ok(())
    }
}

/// Jalankan ekstraksi atas satu dokumen `siap`. Mengembalikan jumlah
/// usulan yang masuk antrean. Err = pesan siap tampil (422).
pub async fn ekstrak_dokumen(dokumen_id: u64, fokus: Option<&str>) -> Result<usize, String> {
    let dokumen = pastikan_bisa_ekstrak(dokumen_id).await?;
    let (provider, model) = crate::pengetahuan::fungsi_provider("ekstrak", dokumen.usaha_id).await?;
    crate::kuota::pakai_ai(dokumen.usaha_id, &provider).await?;
    let potongan = PotonganDokumen::query()
        .filter(PotonganDokumen::dokumen_id.eq(dokumen_id))
        .order_by(PotonganDokumen::urutan.asc())
        .get()
        .await
        .unwrap_or_default();
    if potongan.is_empty() {
        return Err("dokumen tidak mempunyai potongan teks".to_owned());
    }
    // Teks utuh ternormalisasi untuk verifikasi kutipan + peta potongan.
    let teks_utuh = normalisasi_spasi(&potongan.iter().map(|p| p.isi.clone()).collect::<Vec<_>>().join("\n"));
    let peta_potongan: Vec<(u64, String)> = potongan.iter().map(|p| (p.id, normalisasi_spasi(&p.isi))).collect();

    // Bagi potongan menjadi batch sesuai anggaran.
    let mut daftar_batch: Vec<String> = Vec::new();
    let mut batch = String::new();
    for p in &potongan {
        let blok = match &p.judul_seksi {
            Some(j) => format!("[Seksi: {j}]\n{}\n\n", p.isi),
            None => format!("{}\n\n", p.isi),
        };
        if !batch.is_empty() && batch.chars().count() + blok.chars().count() > ANGGARAN_BATCH {
            daftar_batch.push(std::mem::take(&mut batch));
        }
        batch.push_str(&blok);
    }
    if !batch.is_empty() {
        daftar_batch.push(batch);
    }

    // Panggil AI per batch SECARA BERURUTAN. Ekstraksi berjalan sebagai
    // job antrean (bukan request HTTP) jadi durasi total bukan masalah;
    // panggilan paralel justru ditolak provider dengan 429 (batas
    // konkurensi upstream — terbukti live 2026-12-05).
    let mut mentah: Vec<(String, String, String, String)> = Vec::new();
    for teks_batch in &daftar_batch {
        mentah.extend(panggil_batch(&provider, &model, fokus, teks_batch).await?);
    }

    // Usulan yang masih menunggu untuk dokumen ini tidak digandakan
    // bila ekstraksi dijalankan ulang.
    let menunggu: std::collections::BTreeSet<String> = UsulanSumberData::query()
        .filter(UsulanSumberData::dokumen_id.eq(dokumen.id) & UsulanSumberData::status.eq("menunggu"))
        .get()
        .await
        .unwrap_or_default()
        .iter()
        .map(|u| u.kunci.clone())
        .collect();

    // Dedupe per kunci (yang pertama menang), verifikasi kutipan, simpan.
    let mut sudah: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut dibuat = 0usize;
    for (kunci_mentah, label, nilai, kutipan) in &mentah {
        let kunci = slug_kunci(kunci_mentah);
        if kunci.is_empty() || !sudah.insert(kunci.clone()) || menunggu.contains(&kunci) {
            continue;
        }
        if nilai_kosong(nilai) {
            continue; // "tidak disebutkan" bukan fakta — buang.
        }
        let kutipan_norm = normalisasi_spasi(kutipan);
        let mut kutipan_simpan = kutipan.clone();
        let mut kutipan_valid = !kutipan_norm.is_empty() && teks_utuh.contains(&kutipan_norm);
        if !kutipan_valid {
            // Perbaikan kabur: kutipan nyaris verbatim (beda spasi/tanda
            // baca dari teks hasil ekstrak PDF) diganti potongan persis
            // dari dokumen dan dinyatakan valid.
            if let Some(hasil) = perbaiki_kutipan(&kutipan_norm, &teks_utuh) {
                kutipan_simpan = hasil;
                kutipan_valid = true;
            }
        }
        let kutipan_simpan_norm = normalisasi_spasi(&kutipan_simpan);
        let potongan_id = if kutipan_valid {
            peta_potongan
                .iter()
                .find(|(_, isi)| isi.contains(&kutipan_simpan_norm))
                .map(|(id, _)| *id)
        } else {
            None
        };
        let label_simpan = if label.is_empty() {
            kunci.as_str()
        } else {
            label.as_str()
        };
        if create!(UsulanSumberData {
            usaha_id: dokumen.usaha_id,
            dokumen_id: dokumen.id,
            potongan_id: potongan_id,
            kunci: kunci.as_str(),
            label: label_simpan,
            nilai: nilai.as_str(),
            kutipan_sumber: kutipan_simpan.as_str(),
            kutipan_valid: kutipan_valid,
            fokus: fokus.map(str::trim).filter(|s| !s.is_empty()),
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

/// Cek drift sesudah dokumen diproses ulang: fakta resmi yang kutipan
/// sumbernya tidak lagi ada di potongan baru ditandai `perlu_ditinjau`.
/// Best-effort — tidak pernah melempar ke pemanggil (pipeline dokumen).
pub async fn periksa_drift_dokumen(dokumen_id: u64) {
    let fakta = FaktaSumberData::query()
        .filter(FaktaSumberData::dokumen_id.eq(dokumen_id))
        .get()
        .await
        .unwrap_or_default();
    if fakta.is_empty() {
        return;
    }
    let potongan = PotonganDokumen::query()
        .filter(PotonganDokumen::dokumen_id.eq(dokumen_id))
        .get()
        .await
        .unwrap_or_default();
    let teks_utuh = normalisasi_spasi(&potongan.iter().map(|p| p.isi.clone()).collect::<Vec<_>>().join("\n"));
    for mut f in fakta {
        let hilang = match &f.kutipan_sumber {
            Some(k) => {
                let kn = normalisasi_spasi(k);
                kn.is_empty() || !teks_utuh.contains(&kn)
            }
            None => false,
        };
        if hilang && !f.perlu_ditinjau {
            let _ = update!(f { perlu_ditinjau: true }).await;
        }
    }
}

/// Tandai semua fakta dari satu dokumen sebagai perlu ditinjau (dokumen
/// dihapus: fakta tetap hidup, asal-usulnya yang hilang).
pub async fn tandai_drift_dokumen(dokumen_id: u64) {
    let fakta = FaktaSumberData::query()
        .filter(FaktaSumberData::dokumen_id.eq(dokumen_id) & FaktaSumberData::perlu_ditinjau.eq(false))
        .get()
        .await
        .unwrap_or_default();
    for mut f in fakta {
        let _ = update!(f { perlu_ditinjau: true }).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalisasi_dan_slug() {
        assert_eq!(normalisasi_spasi("  a\n\n b\t c "), "a b c");
        assert_eq!(slug_kunci("Kuota Peserta!"), "kuota_peserta");
        assert_eq!(slug_kunci("tanggal-kopdar"), "tanggal_kopdar");
        assert_eq!(slug_kunci("  Harga (Rp) "), "harga_rp");
    }

    #[test]
    fn parse_entri_defensif() {
        let v = parse_entri(
            "baik: [{\"kunci\": \"kuota_peserta\", \"label\": \"Kuota\", \"nilai\": \"20 orang\", \"kutipan_sumber\": \"Kuota peserta 20 orang.\"}, {\"kunci\": \"\", \"nilai\": \"x\", \"kutipan_sumber\": \"y\"}]",
        );
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].0, "kuota_peserta");
        assert!(parse_entri("bukan json").is_empty());
    }

    #[test]
    fn parse_entri_selamatkan_array_terpotong() {
        // Keluaran terpotong batas token di tengah objek ketiga
        // (kasus live 2026-12-05): dua objek lengkap harus selamat.
        let terpotong = "[{\"kunci\": \"tanggal\", \"label\": \"Tanggal\", \"nilai\": \"5 Desember 2026\", \"kutipan_sumber\": \"Sabtu, 5 Desember 2026\"}, \
            {\"kunci\": \"kuota\", \"label\": \"Kuota\", \"nilai\": 20, \"kutipan_sumber\": \"Kuota 20 orang.\"}, \
            {\"kunci\": \"lokasi\", \"label\": \"Lokasi\", \"nilai\": \"Arrah\", \"kutipan_sumber\": \"di Arrah Pulang Co";
        let v = parse_entri(terpotong);
        assert_eq!(v.len(), 2, "{v:?}");
        assert_eq!(v[0].0, "tanggal");
        // Nilai numerik tanpa kutip tetap diterima sebagai teks.
        assert_eq!(v[1].2, "20");
    }

    #[test]
    fn perbaiki_kutipan_nyaris_verbatim() {
        let dok = normalisasi_spasi("Kopdar pukul 19.00– 21. 00 WIB di Arrah Pulang Coffee, Berkoh. Acara gratis.");
        // Kutipan model: tanda hubung rapat + tanpa "21. 00" terpisah.
        let hasil = perbaiki_kutipan("pukul 19.00–21.00 WIB di Arrah Pulang Coffee, Berkoh.", &dok);
        assert!(hasil.is_some(), "kutipan nyaris harus bisa diperbaiki");
        let hasil = hasil.unwrap();
        assert!(dok.contains(&hasil), "hasil harus potongan persis dokumen: {hasil}");
        // Kutipan karangan total tidak boleh "diperbaiki" jadi valid.
        assert!(perbaiki_kutipan("Hadiah utama berupa satu unit laptop gaming terbaru.", &dok).is_none());
        // Kutipan terlalu pendek tidak dicoba.
        assert!(perbaiki_kutipan("Arrah Pulang", &dok).is_none());
    }

    #[test]
    fn nilai_kosong_terdeteksi() {
        assert!(nilai_kosong("tidak disebutkan"));
        assert!(nilai_kosong("Tidak tercantum di dokumen"));
        assert!(!nilai_kosong("20 orang"));
    }
}
