# ULTIWA Rencana 5 — Latihan & Ujian Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** ULTIWA punya sesi latihan & ujian internal: bot siswa (fungsi AI `siswa`) berlatih melawan tumpukan penjawab ULTIWA sendiri (bank ≥80% + unit → AI fungsi `balas`, TANPA pernah mengirim WhatsApp), bot juri (fungsi AI `juri`) menilai sesi dan mengusulkan koreksi bank; usulan yang disetujui pemilik masuk `bank_jawaban` — semua teruji dengan AI di-fake.

**Architecture:** Modul Rust baru `app/src/latihan/` (mesin sesi + job antrean `JalankanLatihan` + parser juri defensif). Inti keputusan penjawab DIEKSTRAK dari `autoreply/` menjadi `autoreply::putuskan_jawaban(usaha_id, teks, konteks)` — murni keputusan (bank/AI) tanpa kirim, tanpa log, tanpa guard kanal; `autoreply::proses` memakai fungsi yang sama untuk langkah bank+AI-nya (guard handoff/jeda tetap khusus kanal), dan latihan memakai fungsi yang sama persis. Tabel baru: `sesi_latihan`, `pesan_latihan`, `usulan_bank`. Panel: halaman Latihan & Ujian.

**Tech Stack:** Rust ≥1.99 `laravel-rust` 0.2 (queue database; test memakai koneksi `sync` sehingga job jalan inline), `ai::pemanggil::panggil` (fake via `client::fake`); panel ozorapanel (React 19 + TanStack Router).

**Spec:** [`docs/PRD.md`](../../PRD.md) §4 no.8 ("bot siswa dan bot juri, masing-masing dengan provider dan model sendiri; koreksi dari latihan memperbarui bank") · Aturan sync 2026-12-04 20:09 (TANPA push GitHub; checkpoint lokal saja, push DEFERRED ke sync final pasca-Rencana 7 + audit).

## Global Constraints

- Jangan pernah menjalankan atau menulis `sudo`, `su`, atau `doas`.
- **TIDAK ADA push GitHub.** Push DEFERRED ke sync final.
- **Latihan TIDAK PERNAH mengirim pesan WhatsApp/jalur apa pun.** Mesin hanya memakai inti keputusan (`putuskan_jawaban`) yang tidak punya akses kirim; test membuktikan nol baris `pesan` percakapan dan nol panggilan jalur selama sesi.
- Tidak ada panggilan AI asli di test — semua lewat `client::fake` (tiga provider terpisah per fungsi: siswa/balas/juri, base_url berbeda supaya fake bisa dibedakan).
- Kegagalan AI (fungsi belum diatur / provider error) TIDAK melempar: sesi ditutup `selesai` dengan ringkasan galat yang jelas di `ringkasan_juri`, tanpa state korup.
- Output juri yang tidak bisa di-parse → sesi tetap `selesai`, `ringkasan_juri` = teks mentah juri, TANPA usulan dan TANPA skor (tidak mengarang).
- Layanan hanya lewat `ultiwa-ctl.sh`/`start-ultiwa.sh`; jangan sentuh DANWA; verifikasi DANWA publik 200 di penutup.

## Keputusan yang dicatat

1. **Ekstraksi inti keputusan (bukan duplikasi):** `autoreply::putuskan_jawaban(usaha_id, teks, konteks: &[(bool masuk, String isi)]) -> KeputusanJawaban { sumber: Bank{skor} | Ai | Gagal, teks: Option<String>, alasan: String }`. Isinya = langkah (2) bank + (3) AI dari `proses` yang lama: cari bank aktif usaha → `cari_cocok` ≥0.80 + unit → `render` (gagal render → lanjut AI, alasan dicatat) → AI fungsi `balas` dengan prompt sistem `usaha.gaya_bahasa` (atau bawaan) + konteks. `proses` mempertahankan guard (auto_reply mati, sistem lama, jeda bot, jeda per chat), handoff, pengiriman via `balas_teks`, `terakhir_dibalas_pada`, dan pencatatan `log_autoreply` — perilaku & test Rencana 4 tidak berubah.
2. **Job antrean:** `#[job] JalankanLatihan { sesi_id }` di `app/src/latihan/mod.rs`, di-dispatch dari `POST /api/latihan`. API mengembalikan sesi `berjalan` seketika; worker menjalankan sesi; di test koneksi antrean `sync` menjalankan job inline sehingga test boleh menegaskan sesi sudah `selesai`. Klien panel me-poll `GET /api/latihan/{id}`.
3. **Format JSON juri (didokumentasikan di prompt sistem juri):**
   ```json
   {
     "skor": 85,
     "ringkasan": "penilaian umum sesi",
     "skor_giliran": [90, 80],
     "usulan": [
       {"pemicu": "harga cuci motor berapa", "jawaban": "Cuci motor Rp25.000", "kata_unit": "motor"}
     ]
   }
   ```
   - `skor`: wajib untuk mode `ujian` (di-clamp 0–100); untuk `latihan` boleh null/diabaikan (penilaian kualitatif di `ringkasan`).
   - `skor_giliran`: opsional; bila panjangnya sama dengan jumlah giliran CS, diisikan ke `pesan_latihan.skor_giliran` per pesan CS; selain itu diabaikan.
   - `usulan`: opsional; entri tanpa `pemicu`/`jawaban` non-kosong dibuang. `kata_unit` boleh null.
   - Parser defensif: cari blok JSON pertama di teks (juri kadang membungkus dengan ```json); gagal total → jalur teks mentah (Keputusan no. di Global Constraints).
4. **Ambang lulus:** pengaturan `latihan.ambang_lulus`, bawaan 70; `lulus = skor >= ambang` hanya untuk mode `ujian` dengan skor valid.
5. **Alur sesi:** untuk setiap giliran (maks `jumlah_giliran`, bawaan 5, rentang 1–10): siswa menghasilkan pesan pelanggan berikutnya (prompt persona memuat nama usaha + topik bila ada + transkrip sejauh ini) → disimpan peran `siswa`; CS menjawab via `putuskan_jawaban` → disimpan peran `cs`. Bila siswa gagal/galat → sesi ditutup dengan ringkasan galat. Bila CS `Gagal` (fungsi `balas` belum diatur dsb.) → sesi ditutup dengan ringkasan alasan itu. Sesudah giliran selesai: juri menilai seluruh transkrip sekali; pesan ringkasan juri disimpan juga sebagai pesan peran `juri` (isi = ringkasan) supaya transkrip panel utuh.
6. **Fungsi juri belum diatur:** sesi tetap `selesai`, `ringkasan_juri = "fungsi juri belum diatur"`, tanpa skor/usulan (sama pola galat bersih, bukan crash).
7. **Persetujuan usulan:** `setujui` hanya dari status `menunggu` → buat baris `bank_jawaban` (usaha dari sesi, `aktif=true`), isi `bank_jawaban_id`, status `disetujui`. `tolak` hanya dari `menunggu` → `ditolak`, tanpa baris bank. Transisi dari status final → 422.

---

### Task 1: Skema + model (sesi_latihan, pesan_latihan, usulan_bank)

**Files:**
- Create: `app/database/migrations/0017_01_01_000000_latihan.rs`
- Create: `app/src/models/sesi_latihan.rs`, `app/src/models/pesan_latihan.rs`, `app/src/models/usulan_bank.rs`
- Modify: `app/src/models/mod.rs`

**Interfaces:**
- `sesi_latihan`: id, usaha_id FK cascade, mode (`latihan|ujian`), topik nullable, status default `berjalan` (`berjalan|selesai`), skor nullable (real), lulus nullable bool, ringkasan_juri nullable text, jumlah_giliran default 5, dibuat_pada, selesai_pada nullable, timestamps.
- `pesan_latihan`: id, sesi_id FK cascade, peran (`siswa|cs|juri`), isi text, skor_giliran nullable (real), waktu, timestamps.
- `usulan_bank`: id, sesi_id FK cascade, pemicu, jawaban, kata_unit nullable, status default `menunggu` (`menunggu|disetujui|ditolak`), bank_jawaban_id nullable, dibuat_pada, timestamps.

- [x] **Step 1: Tulis migrasi + model** mengikuti pola migrasi/model Rencana 4.
- [x] **Step 2: `cargo test` hijau** (migrasi jalan di refresh_database test).

### Task 2: Ekstrak inti keputusan `putuskan_jawaban` dari auto-reply

**Files:**
- Modify: `app/src/autoreply/mod.rs`

**Interfaces:**
- `pub enum SumberJawaban { Bank, Ai, Gagal }`
- `pub struct KeputusanJawaban { pub sumber: SumberJawaban, pub teks: Option<String>, pub skor_bank: Option<f64>, pub alasan: String }`
- `pub async fn putuskan_jawaban(usaha_id: u64, teks: &str, konteks: &[(bool, String)]) -> KeputusanJawaban` — bank (render; gagal render → AI dengan alasan) lalu AI fungsi `balas`; TIDAK mengirim, TIDAK mencatat log, TIDAK menyentuh percakapan/jalur.
- `proses` memakai `putuskan_jawaban` untuk langkah bank+AI; guard + handoff + kirim + log tetap di `proses`.

- [x] **Step 1: Refactor** `proses` mengekstrak langkah bank+AI ke `putuskan_jawaban`.
- [x] **Step 2: Test Rencana 4 tetap hijau** (`cargo test --test autoreply` + suite penuh di penutup).

### Task 3: Mesin latihan + job + parser juri

**Files:**
- Create: `app/src/latihan/mod.rs`
- Modify: `app/src/lib.rs` (`pub mod latihan;`)

**Interfaces:**
- `#[job] JalankanLatihan { sesi_id: u64 }` → `jalankan_sesi(sesi_id)` (fungsi biasa, bisa dipanggil test langsung).
- `parse_juri(teks: &str) -> Option<VerdictJuri { skor: Option<f64>, ringkasan: String, skor_giliran: Vec<f64>, usulan: Vec<UsulanMentah> }>` — murni, unit-test.
- `ambang_lulus() -> f64` dari pengaturan `latihan.ambang_lulus` (bawaan 70).
- Prompt siswa: persona pelanggan usaha (nama usaha, topik bila ada), transkrip berjalan; minta SATU pesan pelanggan berikutnya saja.
- Prompt juri: transkrip lengkap + instruksi format JSON Keputusan 3 + kriteria (ketepatan, kelengkapan, kesesuaian gaya bahasa usaha).

- [x] **Step 1: Unit test parser juri** (JSON bersih, JSON berbalut ```json, teks bukan JSON → None, usulan tak lengkap dibuang, skor di-clamp).
- [x] **Step 2: Implementasi mesin + job** sampai test Task 5 hijau.

### Task 4: API Latihan

**Files:**
- Create: `app/src/http/handlers/latihan.rs`
- Modify: `app/src/http/handlers/mod.rs`, `app/src/routes/web.rs`

**Interfaces:**
- `POST /api/latihan {usaha_id, mode, topik?, jumlah_giliran?}` → 201 sesi `berjalan` + dispatch job. Validasi: usaha ada, mode ∈ {latihan, ujian}, jumlah_giliran 1–10 (bawaan 5) selain itu 422.
- `GET /api/latihan?usaha_id&mode&status` → daftar terbungkus envelope (dengan skor/lulus).
- `GET /api/latihan/{id}` → sesi + `pesan[]` (transkrip urut) + `usulan[]`.
- `POST /api/latihan/{id}/usulan/{usulan_id}/setujui` → buat bank + status disetujui + `bank_jawaban_id`.
- `POST /api/latihan/{id}/usulan/{usulan_id}/tolak` → status ditolak.
- Semua butuh sesi (401 tanpa login), pola `wajib_login` + envelope seperti handler bank.

- [x] **Step 1: Implementasi handler + rute.**

### Task 5: Test integrasi latihan

**Files:**
- Create: `app/tests/latihan.rs`

**Cakupan (semua AI di-fake via `client::fake`, tiga provider terpisah per fungsi):**
- Sesi latihan selesai: pesan siswa tergenerasi, CS menjawab dari bank bila entri cocok (balas provider TIDAK terpanggil) dan dari AI bila tidak cocok; status `selesai`; nol baris `pesan` percakapan (tidak ada kirim jalur).
- Ujian: skor juri tersimpan + `lulus` menurut ambang (kasus lulus dan tidak lulus).
- Usulan juri dari JSON terdokumentasi tersimpan `menunggu`; setujui → baris `bank_jawaban` ada dan ketemu oleh `bank::cari_cocok`; tolak → tidak ada baris bank.
- Output juri tidak ter-parse → sesi `selesai`, ringkasan = teks mentah, nol usulan.
- Fungsi siswa belum diatur → sesi `selesai` dengan ringkasan galat jelas, tanpa pesan siswa.
- API tanpa sesi → 401 (`POST`/`GET /api/latihan`).

- [x] **Step 1: Tulis test, jalankan, implementasi sampai hijau.**

### Task 6: Panel — halaman Latihan & Ujian

**Files:**
- Create: `panel/src/routes/_app/latihan.tsx`
- Modify: `panel/src/config/menu.ts` (entri "Latihan & Ujian", grup ULTIWA), `panel/src/lib/ultiwa-api.ts` (tipe `SesiLatihan`, `PesanLatihan`, `UsulanBank`), route tree (regenerasi TanStack saat build)

**Isi halaman:**
- Form mulai: pemilih usaha (mode satu → usaha utama otomatis; daftar dari `/api/usaha`), mode (Latihan/Ujian), topik opsional, jumlah giliran 1–10.
- Daftar sesi: lencana mode, status, skor + lulus/gagal untuk ujian, waktu.
- Detail: transkrip gaya chat (siswa kiri, CS kanan, catatan juri terpisah), skor ujian besar, daftar usulan dengan tombol Setujui/Tolak (setujui → toast "masuk bank jawaban").
- Polling detail tiap 3 detik selama status `berjalan`. Bahasa Indonesia.

- [x] **Step 1: Implementasi halaman + menu + tipe.**
- [x] **Step 2: `pnpm build` + `pnpm test` hijau.**

### Task 7: Deploy + verifikasi live

- [x] **Step 1: Suite penuh hijau**: cargo, panel, gateway (tak disentuh, tetap jalan).
- [x] **Step 2: Build musl** (`scripts/build-linux.sh`), salin ke deploy, `./bin/ultiwa migrate`, `ultiwa-ctl.sh restart web worker scheduler` (gateway tidak perlu restart).
- [x] **Step 3: Verifikasi live**: `/up` 200; API baru tanpa sesi → 401 (`/api/latihan`); halaman SPA `/latihan` 200; DANWA publik 200.
- [x] **Step 4: Catatan lokal** (daftar file berubah per task untuk rekonstruksi commit final; push DEFERRED).

## Review Focus

1. Latihan tidak pernah menyentuh jalur kirim: inti keputusan tidak punya jalur kirim; test menegaskan nol pesan percakapan. Task 2, 3, 5.
2. Output juri rusak tidak pernah mengarang skor/usulan dan tidak pernah crash. Task 3, 5.
3. Setujui usulan benar-benar memperbarui bank (terbukti lewat `cari_cocok`), tolak tidak. Task 4, 5.
4. Provider/fungsi belum diatur → sesi selesai bersih dengan ringkasan galat, bukan sesi menggantung `berjalan`. Task 3, 5.
5. Test auto-reply Rencana 4 tetap hijau sesudah ekstraksi inti keputusan. Task 2.
6. Latihan live dengan AI asli = MENUNGGU PEMILIK (belum ada key/provider asli) — tidak menghalangi penutupan rencana.
