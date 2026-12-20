# Desain: Pengetahuan Dokumen + Mesin Sinonim (WaBotLearning)

Status: FASE 1 TERIMPLEMENTASI PENUH (2026-12-04, live di wabot.example.com) —
migrasi 0023, modul `pengetahuan`, tab Dokumen + Sinonim di Bank, 5 tool MCP
baru (23 total), tes desain §11 semua hijau (cargo + panel + gateway).
Tanggal: 2026-12-04. Konteks: lanjutan Rencana 4 (Bank + Sumber Data) dan
Rencana 5 (Latihan & Ujian). Semua fitur berinduk ke `usaha_id` — tidak ada
data lintas usaha, sama seperti modul lain.

## 1. Tujuan

1. Usaha bisa mengunggah dokumen product knowledge (katalog, daftar harga,
   SOP, FAQ panjang) tanpa mengetik ulang ke Bank Jawaban.
2. CS (auto-reply live) dan bot Latihan menjawab dari dokumen itu.
3. Pencarian tetap menemukan jawaban walau pelanggan memakai kata berbeda
   (sinonim), bahasa chat (singkatan), atau salah ketik (typo) — masalah
   utama pencarian kata kunci polos.

Pemakai hasil pencarian: (a) pipa auto-reply, (b) bot siswa (membuat
pertanyaan dari dokumen), (c) bot juri (menilai akurasi berdasar dokumen).

## 2. Model data

- `dokumen_pengetahuan`: id, usaha_id, nama, nama_file, tipe
  (pdf|docx|txt|md|csv), ukuran, hash_isi (deteksi unggahan dobel),
  status (antre|memproses|siap|gagal + alasan_gagal), jumlah_potongan,
  aktif, dibuat_pada, diperbarui_pada.
- `potongan_dokumen`: id, dokumen_id, usaha_id, urutan, judul_seksi, isi.
  Indeks FTS5 atas isi + judul_seksi.
- `grup_sinonim`: id, usaha_id (NULL = kamus dasar global), label,
  kata (JSON array: kata/frasa setara), sumber (dasar|manual|usulan_ai|
  tambang_chat), aktif.
- `kata_kamus`: id, usaha_id, kata, frekuensi_dokumen, frekuensi_chat,
  punya_grup (bool) — kosakata hasil tambang (lihat §5), untuk panel
  "Kata Teks" dan "Kata Biasa".
- `pertanyaan_tak_terjawab`: id, usaha_id, teks, sumber (latihan|live),
  jumlah_kejadian, status (baru|sudah_dipetakan|diabaikan), dibuat_pada.
- File asli: `storage/pengetahuan/<usaha_id>/<dokumen_id>.<ext>`.
  Hapus dokumen = file + potongan terhapus. Nonaktif = dikecualikan dari
  pencarian, file tetap ada. (Konsisten dengan semantik Hapus vs Nonaktif.)

## 3. Pipeline dokumen

Unggah → simpan file → antre (worker) → ekstrak teks per format →
pecah potongan sadar struktur (target 800–1200 karakter, tumpang-tindih
±150, tidak memotong tabel/daftar; judul seksi jadi metadata) → indeks
FTS5 → status `siap`. Gagal jujur: PDF pindaian tanpa lapisan teks
(OCR di luar fase 1) → `gagal: teks tidak terbaca`; format di luar
whitelist ditolak di pintu.

Batas awal (dapat diubah pemilik): per berkas 10 MB; per usaha 20
dokumen / total 100 MB.

## 4. Retrieval

Pertanyaan → normalisasi (§6) → perluasan sinonim (§5) → varian typo
bila perlu (§7) → FTS5 BM25 `WHERE usaha_id = ?` → 4–6 potongan terbaik
→ konteks berlabel sumber ke prompt AI (anggaran ±4.000 token).
Urutan pipa auto-reply: kata serah-terima → bank persis (≥80% + sebut
unit) → dokumen + AI → AI polos → serah ke manusia.

## 5. Sinonim: dari mana sistem tahu bidang usaha?

Kamus tidak ditebak dari nol. Empat sumber, semuanya berakhir sebagai
USULAN yang disetujui pemilik (pola usulan_bank yang sudah ada):

1. **Kamus dasar global** — kosakata dagang Indonesia umum (ongkir =
   biaya kirim = biaya pengiriman; cicilan = angsuran = kredit; stok =
   persediaan; garansi = jaminan; dst.), berlaku semua usaha.
2. **Tambang dokumen usaha itu sendiri** — semua kata bermakna dari
   dokumen yang diunggah diekstrak + dihitung frekuensinya
   (`kata_kamus`). Kata yang sudah muncul di dokumen dan cocok pola kamus
   dasar langsung dipasangkan; kata bidang (mis. usaha cuci mobil:
   "detailing, poles, coating, salon") dikelompokkan sebagai kandidat.
3. **Usulan AI per bidang** — provider AI (fungsi khusus "sinonim",
   dapat dipilih pemilik) diberi konteks: kategori usaha + sampel
   kosakata dokumen + daftar grup yang sudah ada → mengusulkan grup
   sinonim bidang itu. Masuk antrean usulan, pemilik menyetujui/menolak
   per grup. AI tidak pernah menulis langsung ke kamus.
4. **Tambang percakapan nyata** — kata dari chat pelanggan + pertanyaan
   tak terjawab (§8) yang berulang jadi kandidat grup/varian baru.

### Alat "Cari Sinonim" (tombol di UI)
Satu kata/frasa diketik → sistem mengembalikan kandidat gabungan dari:
kamus dasar, kamus usaha, tetangga kata di dokumen (ko-okurensi), dan
AI (bila diaktifkan). Pemilik mencentang yang benar → tersimpan sebagai
satu grup. Ada juga mode "sapu dokumen": AI mengusulkan grup untuk
seluruh kosakata dokumen sekaligus (batch, tetap per-grup disetujui).

### Panel kosakata (di halaman Bank, seksi Sinonim)
- **Kata Teks**: seluruh kata bermakna dari dokumen usaha + frekuensi +
  status (sudah punya grup / belum). Klik kata → Cari Sinonim.
- **Kata Biasa**: kata paling sering dari dokumen + chat pelanggan
  (gabungan frekuensi), diprioritaskan yang belum punya grup — ini
  antrean kerja pemilik mengisi kamus dari yang paling berdampak.

## 6. Normalisasi bahasa chat

- Singkatan baku: yg→yang, dgn→dengan, utk→untuk, gak/nggak→tidak,
  sdh→sudah, blm→belum, brp→berapa, krn→karena, jg→juga, dll.
  (daftar dapat ditambah sebagai grup khusus "normalisasi").
- Pemenggalan imbuhan ringan (pengiriman→kirim, pertanyaan→tanya)
  diterapkan pada kata tanya dan kata indeks saat pencarian.
- Perluasan sinonim bekerja di sisi pertanyaan: kata/frasa diganti
  grup OR-nya; perubahan kamus langsung berlaku tanpa indeks ulang.

## 7. Typo

Tiga lapis, dari otomatis ke terkurasi:

1. **Fallback fuzzy otomatis** — bila pencarian persis 0 hasil, ulangi
   dengan pencocokan samar atas kosakata dokumen (`kata_kamus`):
   jarak edit ≤1 untuk kata ≥5 huruf, ≤2 untuk kata ≥8 huruf,
   dihitung di Rust atas daftar kosakata (bukan atas seluruh teks —
   murah). Kata hasil koreksi dipakai untuk pencarian ulang.
2. **Varian buatan per grup** — untuk tiap kata di grup sinonim, sistem
   dapat membangkitkan varian typo umum (huruf hilang, tertukar,
   ganda, salah tombol tetangga QWERTY) dan menampilkannya saat pemilik
   mengedit grup; varian yang dicentang disimpan sebagai anggota grup
   bertanda `varian_typo` — pencarian mencocokkannya persis.
3. **Typo nyata dari log** — pertanyaan tak terjawab yang mirip (jarak
   edit kecil) dengan kata kamus/dokumen diusulkan sebagai pemetaan
   typo → kata benar, disetujui pemilik sekali klik.

## 8. Lingkaran belajar

Pertanyaan tanpa hasil dokumen dicatat ke `pertanyaan_tak_terjawab`
(dari Latihan maupun live, teragregasi jumlah kejadian). Panelnya ada
di seksi Sinonim: dari satu baris, pemilik bisa (a) buat grup sinonim
baru, (b) petakan ke grup yang ada, (c) jadikan entri Bank, (d) abaikan.
Bot juri boleh melampirkan usulan sinonim pada usulan koreksinya.

## 9. UI

- Halaman **Bank** bertambah dua tab: **Dokumen** (unggah seret/lepas,
  daftar + status indeks + jumlah potongan, pratinjau potongan,
  toggle aktif, menu ⋯: Ganti berkas / Hapus) dan **Sinonim** (daftar
  grup per usaha + kamus dasar terkunci-tampilan, tombol Cari Sinonim,
  panel Kata Teks / Kata Biasa / Tak Terjawab, antrean usulan AI).
- Pemilih usaha mengikuti pola halaman lain. Semua daftar memakai
  pola daftar rapi + menu ⋯ (pelajaran dari perapian Pengaturan AI —
  tanpa dinding chip).

## 10. MCP

Tool baca baru: `pengetahuan_cari` (scope baca; parameter: usaha,
kueri; hasil: potongan + sumber dokumennya) dan `sinonim_daftar`
(baca). Penambahan/penghapusan dokumen & sinonim lewat MCP mengikuti
pola tool ubah yang ada (alasan wajib + jejak).

## 11. Uji wajib

- Isolasi: kueri usaha A tidak pernah mengembalikan potongan/sinonim
  usaha B (uji otomatis).
- Sinonim: pertanyaan "ongkir" menemukan seksi "biaya pengiriman";
  normalisasi "brp ongkirnya kak" menemukan juga.
- Typo: "pengirimn" dan "garansii" menemukan potongan benar lewat
  fallback fuzzy; varian tersimpan cocok persis.
- Pipeline: unggah contoh tiap format → status siap; PDF pindaian →
  gagal jujur; unggahan dobel terdeteksi hash.
- CRUD penuh dokumen & grup sinonim (backend + UI), termasuk
  Hapus vs Nonaktif yang benar.

## 12. Fase

- **Fase 1**: §2–§9 + §11 (FTS5 + sinonim + normalisasi + typo 3 lapis
  + tambang kosakata + Cari Sinonim + usulan AI). Embeddings TIDAK
  termasuk.
- **Fase 2 (bila terbukti perlu)**: embeddings hibrida, OCR, impor
  URL/Drive, versi dokumen.

## 13. Keputusan yang sudah diambil dalam rancangan ini

- Retrieval fase 1 = FTS5 + perluasan sinonim (bukan embeddings).
- UI = tab di halaman Bank (satu rumah pengetahuan).
- Langsung dipakai auto-reply live DAN Latihan sejak fase 1.
- Batas awal 10 MB/berkas, 20 dokumen/usaha — menunggu konfirmasi
  pemilik bila katalognya lebih besar.
