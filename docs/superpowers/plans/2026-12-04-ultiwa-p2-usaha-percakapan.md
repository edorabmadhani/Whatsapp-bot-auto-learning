# ULTIWA Rencana 2 — Usaha, Nomor Official, Percakapan Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** ULTIWA punya Usaha (dengan aturan mode usaha), daftar Nomor unified (official diturunkan
dari koneksi Kirim), kontrak jalur §9.2 (`PesanMasuk` + `KirimPesan`), webhook Kirim + cadangan
`kirim:sinkron`, template pesan, dan halaman Percakapan (inbox omnichannel) — semua teruji dengan
fake Kirim, terpasang live di https://chat.ozolab.id.

**Architecture:** Melanjutkan Rencana 1: satu app Laravel Rust di `app/` + SQLite. API panel di grup
`web` (sesi), webhook Kirim di grup `api` (tanpa sesi, diverifikasi `webhook_secret` per koneksi).
Layanan domain baru di `app/src/jalur/` (kontrak jalur) dan `app/src/percakapan/` (impor pesan
masuk, dipakai webhook DAN `kirim:sinkron` supaya dedupe tidak dobel). Panel ozorapanel di `panel/`
memakai pola `minta()` dari `pengaturan/ultiwa.tsx` (fetch origin sama + XSRF).

**Tech Stack:** Rust ≥1.99, `laravel-rust` 0.2 (database-sqlite), ozorapanel (Vite 8, React 19, TS,
Tailwind 4, TanStack Router, pnpm). Kirim API `https://api.kirim.ozolab.id/v1`.

**Spec:** [`docs/PRD.md`](../../PRD.md) §3.1–3.3, §4 no.3 & 5, §7 (Kirim + fallback polling), §9.2,
§9.4 · Peta: [`2026-12-04-ultiwa-roadmap.md`](2026-12-04-ultiwa-roadmap.md) · Fondasi:
[`2026-12-04-ultiwa-p1-fondasi.md`](2026-12-04-ultiwa-p1-fondasi.md)

## Global Constraints

- Jangan pernah menjalankan atau menulis `sudo`, `su`, atau `doas`.
- Rahasia (API key Kirim, webhook secret) tidak masuk repo/log/output test; di JSON hanya `****`+4 terakhir.
- Bentuk balasan JSON panel: `{ "success": bool, "data": ..., "message": string|null }`.
- Kontrak daftar panel (§9.4): query `halaman`, `per_halaman`, `cari`, `urut`; balasan daftar
  `{ "items": [...], "total": n, "halaman": h, "per_halaman": p }` di dalam `data`.
- Mode usaha: `satu` → tepat satu usaha bawaan "Utama" (slug `utama`) dibuat otomatis; POST/DELETE
  `/api/usaha` ditolak 422; panel menyembunyikan pemilih & manajemen usaha. `multi` → CRUD penuh.
- Kirim: header `Authorization: Bearer <key>`, timeout 20 detik, **tanpa retry otomatis untuk POST**,
  setiap POST kirim membawa header `Idempotency-Key` unik.
- Jendela 24 jam (official): balas teks biasa hanya bila `jendela_kedaluwarsa_pada > sekarang`;
  di luar jendela → 422 "Di luar jendela 24 jam — gunakan template", hanya template yang boleh.
- Jalur unofficial di Rencana 2: `KirimPesan` membalas galat "gateway belum tersedia" (Rencana 3).
  Tidak ada kirim pura-pura.
- Konfirmasi balas hidup di PANEL (compose → dialog tinjau/konfirmasi → baru POST). API mengirim
  segera saat dipanggil; panel tidak pernah mengirim pada klik pertama.
- Webhook: secret dibandingkan constant-time; nomor/secret tak dikenal → 401/404 tanpa membocorkan
  mana yang salah. Duplikat (id eksternal sama) tidak membuat `pesan` ganda.
- Nomor pelanggan tampil utuh hanya di panel pemilik; tidak ditulis ke log/output test.
- Teks UI Bahasa Indonesia. Port hanya 127.0.0.1. DANWA tidak boleh terganggu.

## Review Focus

1. Mode `satu`: usaha "Utama" selalu ada tepat satu; usaha kedua tidak bisa dibuat/dihapus (422). Task 1.
2. Nomor official selalu berasal dari `koneksi_kirim`; menghapus koneksi tidak menghapus riwayat
   percakapan (nomor ditandai nonaktif lewat status, bukan dihapus diam-diam). Task 2.
3. Webhook dengan secret salah → 401 dan tidak ada baris baru; payload duplikat → tetap 1 pesan. Task 5.
4. `kirim:sinkron` mengimpor yang terlewat webhook dengan dedupe yang sama. Task 6.
5. Balas di luar jendela 24 jam pada nomor official → 422; balas template tetap jalan. Task 4 & 7.
6. POST ke Kirim membawa `Idempotency-Key`, timeout 20 dtk, dan tidak di-retry otomatis. Task 4.
7. Semua endpoint panel tanpa login → 401. Setiap task.

---

### Task 1: Usaha CRUD + aturan mode usaha

**Files:**
- Create: `app/database/migrations/0007_01_01_000000_usaha.rs`, `app/src/models/usaha.rs`, `app/src/http/handlers/usaha.rs`
- Modify: `app/src/models/mod.rs`, `app/src/http/handlers/mod.rs`, `app/src/routes/web.rs`
- Test: `app/tests/usaha.rs`

**Interfaces:**
- Produces:
  - Tabel `usaha(id, nama, slug unique, aktif bool default true, dibuat_pada, created_at, updated_at)`.
  - `Usaha::utama() -> laravel::Result<Usaha>` — cari slug `utama`, buat bila belum ada (dipakai mode `satu`).
  - `GET /api/usaha` → daftar (kontrak §9.4). `POST /api/usaha {nama}` → 201, slug dari nama
    (huruf kecil, spasi→`-`, unik dengan sufiks angka bila bentrok).
  - `PATCH /api/usaha/{id} {nama?, aktif?}`; `DELETE /api/usaha/{id}` → 204 (soft: `aktif=false`
    bila sudah dipakai nomor/percakapan — di Rencana 2 belum ada pemakai, tetap hard delete hanya
    bila belum dipakai; sederhanakan: DELETE menonaktifkan (`aktif=false`) dan mengembalikan 204).
  - Mode `satu`: POST → 422 "Mode satu usaha: hanya ada usaha Utama"; DELETE usaha `utama` → 422.

- [x] **Step 1: Tulis test `app/tests/usaha.rs` (gagal dulu).**
  - `mode_satu_utama_otomatis`: GET → tepat 1 item, `nama == "Utama"`, `slug == "utama"`.
  - `mode_satu_tolak_tambah_dan_hapus`: POST → 422; DELETE id utama → 422; jumlah tetap 1.
  - `mode_multi_crud_penuh`: PATCH pengaturan `mode_usaha=multi`; POST `{nama:"Cuci Mobil"}` → 201
    `slug == "cuci-mobil"`; PATCH nama → berubah; DELETE → 204 dan GET tidak memuatnya (aktif=false disembunyikan dari daftar bawaan? — daftar hanya `aktif=true`).
  - `slug_bentrok_unik`: dua POST nama sama → slug kedua `cuci-mobil-2`.
  - `butuh_login`: GET/POST tanpa `acting_as` → 401.
- [x] **Step 2: Jalankan `cargo test --test usaha`.** Harapan: FAIL (route belum ada).
- [x] **Step 3: Implementasi.** Migrasi + model `#[model(table="usaha")]`; handler memakai
  `Pengaturan::ambil()` untuk mode; `Usaha::utama()` dipanggil di GET dan sebelum POST dicek.
- [x] **Step 4: Jalankan test.** Harapan: PASS.
- [x] **Step 5: Commit** `feat: usaha crud + aturan mode usaha`.

### Task 2: Nomor unified (official dari koneksi Kirim)

**Files:**
- Create: `app/database/migrations/0008_01_01_000000_nomor.rs`, `app/src/models/nomor.rs`, `app/src/http/handlers/nomor.rs`
- Modify: `app/src/http/handlers/kirim.rs` (setelah koneksi tersimpan → pastikan baris `nomor` official ada), `app/src/models/mod.rs`, `app/src/http/handlers/mod.rs`, `app/src/routes/web.rs`
- Test: `app/tests/nomor.rs`

**Interfaces:**
- Produces:
  - Tabel `nomor(id, nomor unique, jalur check in ('official','unofficial'), usaha_id nullable FK,
    koneksi_kirim_id nullable FK unique, label nullable, dipakai_sistem_lama bool default false,
    auto_reply bool default false, status text default 'terhubung' untuk official /
    'belum-terhubung' unofficial, dibuat_pada, created_at, updated_at)`.
  - `Nomor::dari_koneksi(&KoneksiKirim) -> laravel::Result<Nomor>` — upsert baris official.
  - `GET /api/nomor` → daftar `{id, nomor, jalur, usaha_id, usaha_nama, label, dipakai_sistem_lama,
    auto_reply, status}` (kontrak §9.4).
  - `PATCH /api/nomor/{id} {usaha_id?, label?, dipakai_sistem_lama?}` — usaha_id harus ada (422 bila tidak).
  - Menghapus koneksi Kirim: baris nomor official-nya tetap ada, `koneksi_kirim_id=null`,
    `status='terputus'` (riwayat aman).

- [x] **Step 1: Tulis test `app/tests/nomor.rs` (gagal dulu).** Pakai fake Kirim `/me` seperti `tests/kirim.rs`.
  - `koneksi_menjadi_nomor_official`: POST `/api/kirim` → GET `/api/nomor` memuat nomor itu,
    `jalur == "official"`, `usaha_id == null`.
  - `tempel_ke_usaha`: mode multi + buat usaha; PATCH nomor `{usaha_id}` → GET memuat `usaha_id` + `usaha_nama`.
  - `usaha_tidak_ada_422`: PATCH `{usaha_id: 9999}` → 422.
  - `label_dan_sistem_lama`: PATCH `{label:"CS Utama", dipakai_sistem_lama:true}` → tersimpan.
  - `hapus_koneksi_nomor_tetap`: DELETE `/api/kirim/{id}` → nomor tetap terdaftar, `status == "terputus"`.
  - `butuh_login`: GET/PATCH tanpa login → 401.
- [x] **Step 2: Jalankan `cargo test --test nomor`.** Harapan: FAIL.
- [x] **Step 3: Implementasi.** `kirim::store` memanggil `Nomor::dari_koneksi` setelah simpan;
  `kirim::destroy` menonaktifkan nomor terkait dalam transaksi yang sama (tanpa menghapus baris).
  Backfill: GET `/api/nomor` juga menyelaraskan koneksi lama yang belum punya baris nomor
  (koneksi dari Rencana 1) lewat `dari_koneksi` untuk setiap koneksi tanpa nomor.
- [x] **Step 4: Jalankan test.** Harapan: PASS (suite `kirim` lama tetap hijau).
- [x] **Step 5: Commit** `feat: daftar nomor unified (official dari koneksi kirim)`.

### Task 3: Template pesan per usaha

**Files:**
- Create: `app/database/migrations/0009_01_01_000000_template_pesan.rs`, `app/src/models/template_pesan.rs`, `app/src/http/handlers/template.rs`
- Modify: `app/src/models/mod.rs`, `app/src/http/handlers/mod.rs`, `app/src/routes/web.rs`
- Test: `app/tests/template.rs`

**Interfaces:**
- Produces:
  - Tabel `template_pesan(id, usaha_id FK, nama, bahasa default 'id', isi, aktif bool default true, dibuat_pada, created_at, updated_at)`; unik `(usaha_id, nama, bahasa)`.
  - `GET /api/template?usaha_id=` (kontrak §9.4), `POST /api/template {usaha_id, nama, bahasa?, isi}` → 201,
    `PATCH /api/template/{id}`, `DELETE /api/template/{id}` → 204 (nonaktifkan).
  - Mode `satu`: `usaha_id` boleh kosong → usaha Utama.

- [x] **Step 1: Tulis test.** CRUD penuh; nama ganda satu usaha → 422; usaha tak ada → 422;
  `usaha_id` kosong di mode satu → masuk usaha Utama; tanpa login → 401.
- [x] **Step 2: Jalankan `cargo test --test template`.** Harapan: FAIL.
- [x] **Step 3: Implementasi.**
- [x] **Step 4: Jalankan test.** Harapan: PASS.
- [x] **Step 5: Commit** `feat: template pesan per usaha`.

### Task 4: Kontrak jalur §9.2 + kirim official

**Files:**
- Create: `app/src/jalur/mod.rs`
- Modify: `app/src/kirim/mod.rs` (metode `kirim_pesan`, `kirim_template`, `daftar_percakapan`), `app/src/lib.rs`
- Test: `app/tests/jalur.rs`

**Interfaces:**
- Produces:
  - `struct PesanMasuk { nomor_id: u64, pengirim: String, grup: bool, grup_id: Option<String>,
    teks: Option<String>, media: Option<serde_json::Value>, waktu: Timestamp }`.
  - `enum GalatKirimPesan { JendelaTutup, GatewayBelumTersedia, KeyDitolak, TakTerjangkau, Lain(String) }`.
  - `jalur::kirim_pesan(nomor: &Nomor, tujuan: &str, isi: &str, jendela_terbuka: bool) -> Result<String /*id eksternal*/, GalatKirimPesan>`:
    official → cek jendela dulu (false → `JendelaTutup`), lalu `KlienKirim::kirim_pesan`;
    unofficial → `GatewayBelumTersedia`.
  - `jalur::kirim_template(nomor, tujuan, template: &TemplatePesan, parameter: &[String]) -> Result<String, GalatKirimPesan>` — tanpa cek jendela.
  - `KlienKirim::kirim_pesan(tujuan, isi, idempotensi)`: `POST {base}/messages` JSON
    `{to, type:"text", text:{body}}`, header `Idempotency-Key: <idempotensi>`, timeout 20 dtk,
    tanpa retry; balasan `data.id` jadi id eksternal.
  - `KlienKirim::kirim_template(tujuan, nama, bahasa, parameter, idempotensi)`:
    `POST {base}/messages` JSON `{to, type:"template", template:{name, language:{code}, components:[{type:"body", parameters:[{type:"text", text}]}]}}` (components hanya bila parameter non-kosong).
  - `KlienKirim::daftar_percakapan()`: `GET {base}/conversations` → `Vec<PercakapanKirim>` mentah
    untuk Task 6 (`{id, wa_id/nomor kontak, nama, pesan terakhir, id pesan, waktu}` — bentuk
    dinormalisasi di lapisan impor, bukan di klien).

- [x] **Step 1: Tulis test `app/tests/jalur.rs` dengan `client::fake()`.**
  - `kirim_teks_official`: fake POST `/messages` → 200 `{"data":{"id":"wamid.1"}}`; assert hasil id;
    `http.assert_sent` memeriksa header `idempotency-key` non-kosong + `authorization` Bearer +
    body `to`/`text.body` benar; jumlah request POST tepat 1 (tanpa retry) walau fake membalas 500
    pada skenario kedua → galat, tetap 1 request.
  - `jendela_tutup_ditolak`: `jendela_terbuka=false` → `JendelaTutup`, nol request terkirim.
  - `unofficial_gateway_belum_tersedia`: nomor unofficial → galat dengan pesan "gateway belum tersedia".
  - `kirim_template_tanpa_jendela`: fake menangkap body `type == "template"`, `template.name` benar.
- [x] **Step 2: Jalankan `cargo test --test jalur`.** Harapan: FAIL.
- [x] **Step 3: Implementasi.** Idempotency-Key dibuat pemanggil (`laravel::str::random(32)` di
  lapisan layanan percakapan Task 7; di klien diterima sebagai parameter supaya bisa diuji).
- [x] **Step 4: Jalankan test.** Harapan: PASS.
- [x] **Step 5: Commit** `feat: kontrak jalur + kirim pesan official (idempotency, tanpa retry)`.

### Task 5: Percakapan & pesan — webhook Kirim

**Files:**
- Create: `app/database/migrations/0010_01_01_000000_percakapan_pesan.rs`, `app/src/models/percakapan.rs`, `app/src/models/pesan.rs`, `app/src/percakapan/mod.rs`, `app/src/http/handlers/webhook_kirim.rs`
- Modify: `app/src/models/mod.rs`, `app/src/http/handlers/mod.rs`, `app/src/routes/api.rs` (`POST /webhook/kirim`, tanpa sesi + tanpa CSRF sesi)
- Test: `app/tests/webhook_kirim.rs`

**Interfaces:**
- Produces:
  - Tabel `percakapan(id, nomor_id FK, usaha_id nullable snapshot dari nomor, kontak, nama_kontak
    nullable, terakhir_masuk_pada nullable, terakhir_pesan_pada nullable,
    jendela_kedaluwarsa_pada nullable, status_bot check in ('aktif','jeda') default 'aktif',
    dibuat_pada, created_at, updated_at)`; unik `(nomor_id, kontak)`.
  - Tabel `pesan(id, percakapan_id FK, arah check in ('masuk','keluar'), isi nullable, media JSON
    nullable, id_eksternal nullable unique, waktu, dibuat_pada, created_at, updated_at)`.
  - `percakapan::impor(nomor: &Nomor, masuk: PesanMasuk, id_eksternal: Option<&str>) -> laravel::Result<bool /*baru*/>`:
    upsert percakapan, sisip pesan masuk (lewati bila `id_eksternal` sudah ada → `false`),
    perbarui `terakhir_masuk_pada`, `terakhir_pesan_pada`, `jendela_kedaluwarsa_pada = waktu + 24 jam`.
  - `POST /webhook/kirim`: body Kirim `{nomor/telepon tujuan (nomor official), secret?, pesan:{...}}`
    + header `X-Webhook-Secret` diterima juga. Urutan cek: cari koneksi dari nomor tujuan →
    bandingkan secret (header diutamakan, lalu field body) constant-time → 401 bila gagal →
    parse jadi `PesanMasuk` → `impor` → 200 `{success:true}` (duplikat juga 200, tanpa baris baru).
    Nomor tak dikenal → 404. Payload tak terbaca → 422.

- [x] **Step 1: Tulis test `app/tests/webhook_kirim.rs` (gagal dulu).** Siapkan koneksi + nomor lewat fake `/me`.
  - `webhook_simpan_pesan`: POST secret benar → 200; `percakapan` 1 baris (usaha snapshot dari nomor),
    `pesan` 1 baris arah masuk; `jendela_kedaluwarsa_pada == waktu + 24 jam`.
  - `secret_salah_401`: → 401, nol baris.
  - `nomor_tak_dikenal_404`: → 404.
  - `duplikat_tidak_ganda`: POST payload sama dua kali → tetap 1 pesan, keduanya 200.
  - `pesan_kedua_memperbarui`: pesan baru dari kontak sama → percakapan tetap 1, pesan 2,
    `terakhir_masuk_pada` maju.
- [x] **Step 2: Jalankan `cargo test --test webhook_kirim`.** Harapan: FAIL.
- [x] **Step 3: Implementasi.** Perbandingan secret constant-time (bandingkan byte per byte tanpa
  early-exit + cek panjang lewat hash SHA-256 kedua sisi). Route di grup `api` (prefix `/api`?
  TIDAK — webhook harus persis `/webhook/kirim`; bila grup api memaksa prefix, daftarkan di grup
  `web` dengan `without_middleware` sesi/CSRF seperti `/mcp` di Rencana 1 — catat pilihan di sini).
  > Catatan eksekusi: grup `api` memaksa prefix `/api`, jadi webhook didaftarkan di grup `web`
  dengan `without_middleware::<PreventRequestForgery>()` (pola yang sama dengan `/mcp` di
  Rencana 1). Handler tidak memakai sesi sama sekali; secret adalah satu-satunya penjaga.
- [x] **Step 4: Jalankan test.** Harapan: PASS.
- [x] **Step 5: Commit** `feat: webhook kirim + simpan percakapan/pesan (dedupe)`.

### Task 6: `kirim:sinkron` — cadangan polling (PRD §7)

**Files:**
- Create: `app/src/console/kirim_sinkron.rs`
- Modify: `app/src/console/mod.rs` (daftar modul + jadwal), `app/src/percakapan/mod.rs` (fungsi `sinkron_koneksi`)
- Test: `app/tests/sinkron.rs`

**Interfaces:**
- Consumes: `KlienKirim::daftar_percakapan` (Task 4), `percakapan::impor` (Task 5).
- Produces:
  - `percakapan::sinkron_koneksi(k: &KoneksiKirim) -> laravel::Result<usize /*pesan baru*/>`:
    untuk setiap percakapan Kirim, impor pesan masuk yang belum ada (dedupe `id_eksternal`).
  - Perintah `ultiwa kirim:sinkron` menjalankan semua koneksi, mencetak ringkasan jumlah
    (tanpa nomor pelanggan), galat per koneksi tidak menghentikan koneksi lain.
  - Jadwal: `schedule.command("kirim:sinkron")` tiap 5 menit di `console/mod.rs`
    (interval persis mengikuti API scheduler framework; catat bila berbeda).

- [x] **Step 1: Tulis test `app/tests/sinkron.rs`.** Fake `GET /conversations` berisi 2 pesan dari
  1 kontak → `sinkron_koneksi` → 2 pesan baru; panggil lagi → 0 baru (dedupe); satu pesan sudah
  masuk lewat webhook (id sama) → tidak ganda.
- [x] **Step 2: Jalankan `cargo test --test sinkron`.** Harapan: FAIL.
- [x] **Step 3: Implementasi** perintah + jadwal.
- [x] **Step 4: Jalankan test.** Harapan: PASS.
- [x] **Step 5: Commit** `feat: perintah kirim:sinkron terjadwal (cadangan webhook)`.

### Task 7: API Percakapan (daftar, utas, balas, balas-template)

**Files:**
- Create: `app/src/http/handlers/percakapan.rs`
- Modify: `app/src/routes/web.rs`, `app/src/http/handlers/mod.rs`, `app/src/percakapan/mod.rs` (fungsi kirim keluar bersama)
- Test: `app/tests/percakapan.rs`

**Interfaces:**
- Produces:
  - `GET /api/percakapan?usaha_id=&nomor_id=&cari=&halaman=&per_halaman=&urut=` → items
    `{id, nomor_id, nomor (nomor kita), jalur, usaha_id, kontak, nama_kontak, cuplikan terakhir,
    terakhir_pesan_pada, jendela_terbuka: bool, jendela_kedaluwarsa_pada, status_bot}` urut
    `terakhir_pesan_pada` menurun (bawaan). `cari` mencocokkan kontak/nama/isi pesan terakhir (cukup kontak+nama).
  - `GET /api/percakapan/{id}` → percakapan (seperti di atas) + `pesan` menaik per `waktu`
    `{id, arah, isi, media, waktu}`.
  - `POST /api/percakapan/{id}/balas {isi}` → `jalur::kirim_pesan` → simpan `pesan` keluar
    (id_eksternal dari Kirim) + perbarui `terakhir_pesan_pada` → 200 utas terbaru.
    Jendela tutup official → 422 "Di luar jendela 24 jam — gunakan template". Unofficial → 422
    "gateway belum tersedia". Kirim gagal → 502 dan pesan keluar TIDAK disimpan.
  - `POST /api/percakapan/{id}/balas-template {template_id, parameter: []}` → `jalur::kirim_template`
    → simpan pesan keluar berisi teks template ter-render sederhana (`isi` template dengan
    `{{1}}`, `{{2}}` diganti parameter) → 200.

- [x] **Step 1: Tulis test `app/tests/percakapan.rs` (gagal dulu).** Seed lewat webhook (Task 5) + fake Kirim POST.
  - `daftar_dan_filter`: 2 percakapan beda nomor/usaha → filter `usaha_id`/`nomor_id`/`cari` benar; tanpa login 401.
  - `utas_menaik`: GET detail → pesan urut waktu menaik.
  - `balas_dalam_jendela`: fake POST sukses → 200, pesan keluar tersimpan, fake menerima `Idempotency-Key`.
  - `balas_luar_jendela_422`: majukan `jendela_kedaluwarsa_pada` ke masa lalu → 422 dengan pesan jendela; nol request ke Kirim.
  - `balas_template_luar_jendela`: → 200, pesan keluar tersimpan.
  - `kirim_gagal_tidak_tersimpan`: fake POST 500 → 502, pesan keluar 0.
- [x] **Step 2: Jalankan `cargo test --test percakapan`.** Harapan: FAIL.
- [x] **Step 3: Implementasi.**
- [x] **Step 4: Jalankan test.** Harapan: PASS.
- [x] **Step 5: Commit** `feat: api percakapan (daftar, utas, balas, balas template, jendela 24 jam)`.

### Task 8: Halaman panel — Usaha, Nomor, Percakapan

**Files:**
- Create: `panel/src/routes/_app/usaha.tsx`, `panel/src/routes/_app/nomor.tsx`, `panel/src/routes/_app/percakapan.tsx`, `panel/src/lib/ultiwa-api.ts` (helper `minta()` bersama, diekstrak dari pola `ultiwa.tsx`)
- Modify: `panel/src/config/menu.ts` (grup "ULTIWA": Percakapan, Nomor, Usaha), `panel/src/routeTree.gen.ts` (regenerasi oleh build plugin TanStack — jangan sunting tangan bila tergenerasi)

**Interfaces:**
- Consumes: semua API Task 1–3 & 7.
- Produces:
  - **Percakapan**: layout inbox dua kolom — daftar percakapan (filter usaha/nomor/cari) TETAP
    terlihat saat utas terbuka; utas kanan: pesan menaik, lencana jendela (Terbuka s/d … / Tutup),
    kotak compose. Klik "Kirim" membuka dialog tinjau (nomor tujuan + isi) → tombol "Kirim
    sekarang" di dialog yang memanggil POST. Jendela tutup → compose teks diganti pemilih template
    + parameter. Polling daftar+utas tiap 5 detik sebagai cadangan realtime (§9.4).
  - **Usaha**: daftar + form tambah/edit + aktif/nonaktif. Mode `satu`: halaman menampilkan kartu
    info mode satu usaha (manajemen disembunyikan).
  - **Nomor**: seksi Official (dari API, tempel usaha via dropdown bila mode multi, label,
    saklar dipakai_sistem_lama) + seksi Unofficial dengan empty state sadar-mode ("Gateway Baileys
    menyusul di Rencana 3" / disembunyikan bila mode jalur `cloud`).

- [x] **Step 1: Buat `ultiwa-api.ts`** dari pola `minta()` di `ultiwa.tsx` (origin sama, XSRF, envelope).
- [x] **Step 2: Halaman Usaha + Nomor.**
- [x] **Step 3: Halaman Percakapan** (inbox, dialog konfirmasi, pemilih template).
- [x] **Step 4: Menu** — tambah entri Percakapan/Nomor/Usaha.
- [x] **Step 5: Verifikasi panel.** `pnpm typecheck && pnpm lint && pnpm test && pnpm build` → semua hijau, `app/public` terbarui.
- [x] **Step 6: Commit** `feat: halaman panel usaha, nomor, percakapan (inbox)`.

### Task 9: Build, pasang, verifikasi live

**Files:**
- Modify: dokumen ini (kotak centang + catatan eksekusi/adaptasi)

- [x] **Step 1: Suite penuh.** `cd app && cargo test` hijau; panel typecheck/lint/test/build hijau.
- [x] **Step 2: Build statis.** `ULTIWA_BUILD_LOCAL=1 sh scripts/build-linux.sh` → tarball `dist/` baru.
- [x] **Step 3: Pasang.** Ekstrak tarball ke `~/workspace/ultiwa-deploy/` (`bin/ultiwa`, `public/`),
  `~/workspace/ultiwa-deploy/ultiwa-ctl.sh restart web worker scheduler` — hanya lewat ctl, tanpa `pkill -f`.
- [x] **Step 4: Verifikasi live.**
  - `https://chat.ozolab.id/up` → 200.
  - Tanpa login: `GET /api/percakapan`, `/api/usaha`, `/api/nomor` → 401.
  - Rute SPA `/percakapan`, `/usaha`, `/nomor` → 200.
  - `https://unofficial.edorabmadhani.my.id` (DANWA) → 200.
  - Migrasi baru jalan di DB live (tabel `usaha` berisi "Utama").
- [x] **Step 5: Commit** `docs: catatan eksekusi rencana 2`.

## Catatan eksekusi (diisi 2026-12-04, penutup Rencana 2)

- Semua Task 1–9 selesai. Backend `cargo test` 66/66 (36 test baru: usaha 5, nomor 6, template 5,
  jalur 5, webhook 6, sinkron 3, percakapan 6). Panel: typecheck bersih, lint 0 error, test 94/94,
  build sukses. pnpm tidak tersedia di VM ini — dipakai binary setara dari `panel/node_modules/.bin`.
- Adaptasi test jalur: fake HTTP framework menyamarkan nilai header `Authorization` pada rekaman
  di luar konteks request panel (panjang dan 3 karakter terakhir sama, tengah diganti), jadi
  assert nilai persis Bearer di `tests/jalur.rs` dilonggarkan ke awalan `Bearer ` + keberadaan
  header; assert nilai persis tetap tercakup `tests/kirim.rs` (lolos).
- Deploy: binary TIDAK menjalankan migrasi saat boot — setelah binary baru terpasang, jalankan
  `./bin/ultiwa migrate` dari folder deploy (migrasi 0007–0010 terverifikasi `ran` di DB live).
- Usaha "Utama" dibuat malas (lazy) pada GET /api/usaha pertama; di DB live barisnya sudah ada
  (id 1, slug `utama`).
- Status `ultiwa-ctl.sh` untuk web tertulis "sedang restart" padahal proses melayani 200 —
  quirk pencocokan cmdline ctl yang sudah ada sebelum Rencana 2, bukan regresi.

## Yang menunggu pemilik (tidak memblokir Rencana 2)

- API key Kirim asli → webhook live + kirim live + `kirim:sinkron` live (semua jalur kode teruji fake).
- URL webhook `https://chat.ozolab.id/webhook/kirim` + secret per koneksi didaftarkan di panel Kirim oleh pemilik.
