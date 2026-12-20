//! Tambang kosakata: hitung frekuensi kata bermakna dari potongan dokumen
//! dan pesan masuk pelanggan per usaha → `kata_kamus` (untuk panel Kata
//! Teks/Kata Biasa, fallback typo, dan kandidat sinonim).

use std::collections::BTreeMap;

use laravel::model::create;

use crate::models::{KataKamus, Percakapan, Pesan, PotonganDokumen};
use crate::pengetahuan::sinonim;

fn hitung(teks: &str, peta: &mut BTreeMap<String, i64>) {
    for token in crate::bank::normalisasi(teks).split(' ').filter(|s| !s.is_empty()) {
        if token.chars().count() < 3 || !token.chars().any(|c| c.is_alphabetic()) {
            continue;
        }
        if sinonim::kata_henti(token) {
            continue;
        }
        *peta.entry(token.to_owned()).or_default() += 1;
    }
}

/// Hitung ulang seluruh kosakata satu usaha dari nol (dokumen siap +
/// riwayat chat masuk). Mengembalikan jumlah kata.
pub async fn tambang_kata(usaha_id: u64) -> laravel::Result<usize> {
    let mut frek_dok: BTreeMap<String, i64> = BTreeMap::new();
    let potongan = PotonganDokumen::query()
        .filter(PotonganDokumen::usaha_id.eq(usaha_id))
        .get()
        .await
        .unwrap_or_default();
    for p in &potongan {
        hitung(&p.isi, &mut frek_dok);
        if let Some(j) = &p.judul_seksi {
            hitung(j, &mut frek_dok);
        }
    }

    let mut frek_chat: BTreeMap<String, i64> = BTreeMap::new();
    let percakapan = Percakapan::query()
        .filter(Percakapan::usaha_id.eq(usaha_id))
        .get()
        .await
        .unwrap_or_default();
    for p in &percakapan {
        let pesan = Pesan::query()
            .filter(Pesan::percakapan_id.eq(p.id) & Pesan::arah.eq("masuk"))
            .get()
            .await
            .unwrap_or_default();
        for m in &pesan {
            if let Some(isi) = &m.isi {
                hitung(isi, &mut frek_chat);
            }
        }
    }

    // Kata yang sudah menjadi anggota grup sinonim (global + usaha ini).
    let grup = super::semua_grup(usaha_id).await;
    let mut tergrup: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for g in &grup {
        for kata in g.daftar_kata() {
            for token in sinonim::token_teks(&kata) {
                tergrup.insert(token);
            }
        }
    }

    // Tulis ulang baris usaha ini.
    let lama = KataKamus::query()
        .filter(KataKamus::usaha_id.eq(usaha_id))
        .get()
        .await
        .unwrap_or_default();
    for k in lama {
        let _ = k.delete().await;
    }
    let mut semua: BTreeMap<String, (i64, i64)> = BTreeMap::new();
    for (kata, n) in &frek_dok {
        semua.entry(kata.clone()).or_default().0 = *n;
    }
    for (kata, n) in &frek_chat {
        semua.entry(kata.clone()).or_default().1 = *n;
    }
    let jumlah = semua.len();
    for (kata, (fd, fc)) in semua {
        create!(KataKamus {
            usaha_id: usaha_id,
            kata: kata.as_str(),
            frekuensi_dokumen: fd,
            frekuensi_chat: fc,
            punya_grup: tergrup.contains(&kata),
            dibuat_pada: laravel::now(),
        })
        .await?;
    }
    Ok(jumlah)
}

/// Segarkan kolom punya_grup saja (murah; dipanggil sesudah CRUD grup).
pub async fn segarkan_status_grup(usaha_id: u64) -> laravel::Result<()> {
    let grup = super::semua_grup(usaha_id).await;
    let mut tergrup: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    for g in &grup {
        for kata in g.daftar_kata() {
            for token in sinonim::token_teks(&kata) {
                tergrup.insert(token);
            }
        }
    }
    let baris = KataKamus::query()
        .filter(KataKamus::usaha_id.eq(usaha_id))
        .get()
        .await
        .unwrap_or_default();
    for mut k in baris {
        let seharusnya = tergrup.contains(&k.kata);
        if k.punya_grup != seharusnya {
            let _ = laravel::model::update!(k { punya_grup: seharusnya }).await;
        }
    }
    Ok(())
}
