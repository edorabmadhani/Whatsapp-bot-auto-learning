# ULTIWA Rencana 7 — Ringkasan + MCP Lengkap + Rilis Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** Halaman Ringkasan jadi beranda panel (hitungan hari ini WIB, status semua nomor, report menunggu), MCP server lengkap sesuai PRD §9.5 (10 tool baca + 8 tool ubah, cakupan token, `alasan` wajib untuk kirim/posting, jejak audit `jejak_mcp`, nomor pelanggan tersamar, TANPA tool rahasia/nomor/mode/auto-reply), panel dibersihkan dari semua halaman/menu demo ozorapanel, dan paket rilis final (tarball, runbook, README, roadmap).

**Architecture:** Layanan bersama `app/src/ringkasan/` menghitung payload Ringkasan sekali dan dipakai handler panel `GET /api/ringkasan` DAN tool MCP `ringkasan`. Semua tool MCP di `app/src/mcp/alat/` memanggil layanan yang sama dengan API panel (`percakapan::balas_teks`, `report::setujui_report`/`tolak_report` — diekstrak dari handler report supaya posting grup tetap SATU jalur, `latihan` store-equivalent). Handler MCP mencatat setiap `tools/call` ke tabel `jejak_mcp` (argumen diringkas + tersamar) dan menegakkan `alasan` untuk `kirim_balasan`/`setujui_report`. Panel: `index.tsx` diganti Ringkasan; file rute demo dihapus; menu hanya berisi halaman ULTIWA nyata.

**Tech Stack:** Rust ≥1.99 `laravel-rust` 0.2, JSON-RPC manual (pola Plan 1), panel ozorapanel (React 19 + TanStack Router), gateway Node (tidak berubah).

**Spec:** PRD §4 no.10+12, §9.5 (daftar tool, cakupan, audit, aturan `alasan`, pengecualian), §9.4, §10 (masking `62815****930`). Aturan sync 2026-12-04 20:09: TANPA push GitHub; push DEFERRED ke sync final pasca-audit.

## Global Constraints

- Jangan pernah `sudo`. TIDAK ADA push GitHub.
- Posting grup tetap hanya lewat persetujuan: panel `setujui` ATAU tool MCP `setujui_report` (token pemilik sendiri + `alasan` wajib + tercatat di `jejak_mcp`) — keduanya lewat `report::kirim_ke_grup` yang sama. Tidak ada jalur kirim grup kedua.
- Rahasia & nomor pelanggan tidak pernah tampil utuh di output MCP / `jejak_mcp`: masking `samarkan_nomor`.
- Tool ubah butuh cakupan `baca+ubah`; token `baca` → error JSON-RPC `-32001` (pola yang sudah mapan).
- Pengecualian §9.5 ditegakkan test: `tools/list` berisi TEPAT 18 tool yang dispesifikasikan.
- Layanan hanya lewat `ultiwa-ctl.sh`; jangan sentuh DANWA; tidak ada kirim WA asli (semua test di-fake).

## Keputusan yang dicatat

1. **Batas hari WIB:** awal hari = epoch UTC dari 00:00 Asia/Jakarta (UTC+7 tetap): `((epoch+25200)/86400)*86400-25200`. Hitungan dari `pesan` arah `masuk` (kolom `waktu`) + `log_autoreply.keputusan` (`bank`/`ai`/`handoff`) pada jendela yang sama.
2. **`alasan` ditegakkan dua lapis:** handler MCP menolak `kirim_balasan`/`setujui_report` tanpa `alasan` non-kosong (error `-32602`) sebelum tool jalan, dan tool-nya sendiri juga memeriksa.
3. **Jejak audit dicatat untuk SEMUA `tools/call`** (baca + ubah, ok + gagal, termasuk penolakan cakupan) — murah dan memenuhi "setiap panggilan tool ubah tercatat".
4. **Ekstraksi persetujuan report:** logika status+ kirim dipindah ke `report::setujui_report(id)` / `report::tolak_report(id)`; handler panel menjadi pembungkus tipis (perilaku panel tidak berubah, test Plan 6 tetap jadi bukti).
5. **Pembersihan panel = hapus file rute** (bukan sembunyi): pengguna, tagihan, audit (datanya demo dari adapter contoh — bukan data nyata), laporan, integrasi, dan sub-halaman pengaturan demo (merek/seo/surel/telegram/notifikasi/tampilan + index umum demo). Yang dipertahankan dari Pengaturan: sub-halaman ULTIWA. Jejak Audit demo dibuang; jejak MCP nyata hidup di DB (`jejak_mcp`) dan terekspos lewat tidak ada halaman baru di rencana ini.
6. **`mulai_latihan` MCP** membuat sesi `berjalan` + dispatch job yang sama seperti panel (tanpa dispatch di test queue fake tetap tercatat sebagai sesi).

---

### Task 1: Layanan Ringkasan + API `GET /api/ringkasan`

**Files:**
- Create: `app/src/ringkasan/mod.rs`, `app/src/http/handlers/ringkasan.rs`
- Modify: `app/src/lib.rs`, `app/src/http/handlers/mod.rs`, `app/src/routes/web.rs`

**Interfaces:**
- `ringkasan::hitung() -> Value` → `{hari_ini:{pesan_masuk,dijawab_bank,dijawab_ai,handoff}, nomor:[{id,nomor,jalur,status,usaha_id}], report_menunggu:{jumlah, daftar:[{id,grup_id,grup_nama,status,dibuat_pada}]}}` (nomor di API panel tampil utuh — panel adalah milik pemilik yang sudah login; masking hanya untuk MCP).
- `ringkasan::awal_hari_wib(epoch) -> i64` murni + unit test.
- Handler butuh sesi (401 tanpa login).

- [x] **Step 1: Implementasi layanan + handler + rute + unit test batas hari.**

### Task 2: Skema + model `jejak_mcp`

**Files:**
- Create: `app/database/migrations/0019_01_01_000000_jejak_mcp.rs`, `app/src/models/jejak_mcp.rs`
- Modify: `app/src/models/mod.rs`

**Interfaces:** `jejak_mcp`: id, token_mcp_id FK cascade, nama_token, tool, argumen (text, ringkas+tersamar), hasil (`ok|gagal`), waktu, timestamps. Helper `jejak::catat(...)` + `ringkas_argumen(Value) -> String` (masking nomor, potong 300 char) di handler MCP.

- [x] **Step 1: Migrasi + model.**

### Task 3: MCP lengkap — tool baca

**Files:**
- Create: `app/src/mcp/alat/lengkap.rs` (semua tool selain ringkasan), Modify: `app/src/mcp/alat/mod.rs`, `app/src/mcp/alat/ringkasan.rs` (payload diperluas memakai `ringkasan::hitung` + masking), `app/src/mcp/mod.rs` (daftar 18 tool + inputSchema per tool)

**Interfaces (baca, `ubah:false`):** `ringkasan`, `daftar_nomor`, `daftar_usaha`, `daftar_percakapan` (kontak tersamar), `baca_percakapan {percakapan_id}` (kontak tersamar, pesan lengkap), `cari_bank {kata, usaha_id?}`, `daftar_grup`, `daftar_report {status?}`, `baca_report {report_id}`, `hasil_latihan {usaha_id?, batas?}`.

- [x] **Step 1: Implementasi + registrasi.**

### Task 4: MCP lengkap — tool ubah + alasan + audit

**Files:**
- Modify: `app/src/mcp/alat/lengkap.rs`, `app/src/http/handlers/mcp.rs`, `app/src/report/mod.rs` (ekstrak `setujui_report`/`tolak_report`), `app/src/http/handlers/report.rs` (pakai layanan)

**Interfaces (ubah, `ubah:true`):** `kirim_balasan {percakapan_id, isi, alasan*}`, `jeda_bot {percakapan_id}`, `lanjutkan_bot {percakapan_id}`, `ubah_bank {bank_id, pemicu?, jawaban?, kata_unit?, aktif?}`, `tambah_bank {usaha_id, pemicu, jawaban, kata_unit?}`, `setujui_report {report_id, alasan*}`, `tolak_report {report_id}`, `mulai_latihan {usaha_id, mode, topik?, jumlah_giliran?}`. `*` = alasan wajib non-kosong.

- [x] **Step 1: Ekstrak layanan report; implementasi tool ubah; handler menegakkan cakupan + alasan + mencatat jejak untuk semua panggilan.**

### Task 5: Test integrasi MCP + Ringkasan

**Files:**
- Create: `app/tests/ringkasan.rs`; Modify/extend: `app/tests/mcp.rs` (file baru `app/tests/mcp_lengkap.rs` lebih aman)

**Cakupan:** tools/list tepat 18 nama; tiap baca sane di data seed; masking baca_percakapan; token baca ditolak ubah (-32001); alasan kosong ditolak; kirim_balasan lewat fake jalur + jendela official tertutup ditolak; jeda/lanjutkan membalik status_bot; tambah/ubah bank roundtrip; setujui_report posting tepat sekali + tolak tidak pernah; mulai_latihan membuat sesi; jejak_mcp tertulis (ubah + baca, hasil ok/gagal); ringkasan API hitungan benar batas hari ini vs kemarin; 401 tanpa sesi/token.

- [x] **Step 1: Tulis test, jalankan, perbaiki sampai hijau.**

### Task 6: Panel — Ringkasan jadi beranda + bersihkan demo

**Files:**
- Modify: `panel/src/routes/_app/index.tsx` (Ringkasan), `panel/src/config/menu.ts`, `panel/src/lib/ultiwa-api.ts` (tipe Ringkasan), `panel/src/routes/_app/pengaturan.tsx` (hanya ULTIWA)
- Delete: `panel/src/routes/_app/pengguna.tsx`, `tagihan.tsx`, `audit.tsx`, `panel/src/routes/_app/pengaturan/{index,merek,seo,surel,telegram,notifikasi,tampilan}.tsx`, fitur demo terkait bila build menuntut
- Regenerasi: `panel/src/routeTree.gen.ts` (saat build)

**Menu final:** Ringkasan (beranda `/`), Percakapan, Nomor, Usaha, Bank Jawaban, Latihan & Ujian, Grup, Report, Serah Terima, Log Auto-reply, Pengaturan AI, Pengaturan (ULTIWA), Kunci API, Profil.

- [x] **Step 1: Implementasi + hapus demo + `pnpm test`/`typecheck`/`build` hijau (sesuaikan test template yang mengasert demo, catat).**

### Task 7: Paket rilis

**Files:**
- Modify: `scripts/build-linux.sh` (tarball: binary + public + resources + gateway source tanpa node_modules + deploy scripts), `README.md`, `docs/superpowers/plans/2026-12-04-ultiwa-roadmap.md`
- Create: `deploy/muse/README.md` (runbook final)

- [x] **Step 1: Perbarui skrip + dokumen; verifikasi isi tarball; compose VPS dicek statis (gateway service sudah ada sejak P3 — TANPA Docker di VM, ditandai belum teruji runtime).**

### Task 8: Deploy + verifikasi live

- [x] **Step 1: Suite penuh hijau**: cargo, panel, gateway.
- [x] **Step 2: Build musl**, stop layanan via ctl, ganti binary+public+gateway, `./bin/ultiwa migrate`, `ultiwa-ctl.sh restart`.
- [x] **Step 3: Verifikasi live**: `/up` 200; `/api/ringkasan` 401 tanpa sesi; `/mcp` tanpa token 401; SPA `/` = Ringkasan; rute demo yang dihapus → SPA fallback/404 bersih (bukan halaman rusak); DANWA publik 200.
- [x] **Step 4: Catatan lokal** (file berubah per task; push DEFERRED).

## Review Focus

1. §9.5 persis: daftar tool, cakupan, alasan, audit, pengecualian (test tools/list eksak).
2. Satu jalur posting grup: `report::kirim_ke_grup` hanya dari `report::setujui_report`, yang dipanggil panel ATAU MCP.
3. Masking konsisten di output MCP + jejak; tidak ada rahasia di output/jejak/log.
4. Menu panel final: setiap item membuka halaman nyata yang bekerja.
5. Hitungan Ringkasan memakai batas hari WIB, bukan UTC.

## Catatan Eksekusi (2026-12-04, worker Plan 7)

- **Test:** cargo **145/145** (134 baseline + 8 di tests/mcp_lengkap.rs + 2 di tests/ringkasan.rs + 1 unit ringkasan::batas_hari_wib), panel vitest **94/94** + `tsc --noEmit` bersih + `vite build` OK, gateway **15/15**.
- **Deploy:** build musl OK (tarball kini memuat gateway source + deploy scripts); ctl stop → binary+public diganti (cadangan: `ultiwa-deploy/public.bak-r7`) → `./bin/ultiwa migrate` menjalankan `0019_01_01_000000_jejak_mcp` → ctl restart semua layanan. Live: `/up` 200, `/api/ringkasan` tanpa sesi 401, `/mcp` tanpa token 401, SPA `/` 200 (Ringkasan), gateway `/sehat` 200.
- **Menu final panel:** Ringkasan (beranda), Percakapan, Nomor, Usaha, Bank Jawaban, Latihan & Ujian, Grup, Report, Pengaturan AI, Serah Terima, Log Auto-reply, Profil, Pengaturan (hanya sub-halaman ULTIWA; index mengalihkan ke sana), Kunci API. Halaman Kunci API ditulis ulang dari demo data-contoh menjadi manajemen token MCP NYATA (`/api/mcp/token`).
- **Dihapus (demo):** rute pengguna, tagihan, audit (data demo adapter — bukan data nyata), sub-pengaturan merek/seo/surel/telegram/notifikasi/tampilan + index umum demo, folder `src/features/pengguna/`, entri menu Dasbor Modern/Pusat Laporan/Jejak Audit/Integrasi/Tagihan. Rute yang dihapus dilayani fallback SPA (200 + halaman tidak-ditemukan router), bukan halaman rusak. Test panel yang mengasert demo: tidak ada yang perlu diubah — `peran.test.ts` menguji pustaka peran, bukan halaman (94/94 tetap).
- **Satu jalur posting:** `report::setujui_report`/`tolak_report` diekstrak; handler panel + tool MCP `setujui_report` sama-sama lewat sana → `report::kirim_ke_grup`. Audit grep: `kirim_ke_grup` hanya dipanggil `setujui_report`.
- **Adaptasi:** (1) `deploy/muse/README.md` tidak ada sebelumnya — dibuat baru sebagai runbook final. (2) Jejak audit MCP hidup di tabel `jejak_mcp` (terekam untuk SEMUA tools/call termasuk penolakan cakupan/alasan); tidak ada halaman panel baru untuknya di rencana ini. (3) DANWA publik saat penutupan: **530** — stack lokal DANWA sehat (proxy lokal 200) tetapi tunnel-nya sedang dalam siklus gagal yang SUDAH berjalan sebelum jendela deploy Plan 7 (log watchdog DANWA 14:04–14:07 UTC mencatat CONNECT timeout + cloudflared mati; restart ULTIWA 14:08 UTC tidak menyentuh DANWA). Loop penjaga DANWA sendiri yang menangani pemulihan; worker Plan 7 tidak menyentuh DANWA sesuai constraint.
- **MENUNGGU PEMILIK:** sama seperti rencana sebelumnya — pairing nomor unofficial baru untuk ULTIWA, API key Kirim asli, provider AI/9Router + konfigurasi OAuth preset, nomor pemilik di Pengaturan, uji runtime compose VPS di VPS asli (di VM hanya cek statis).
- **Push GitHub: DEFERRED** (aturan sync 2026-12-04 20:09) — checkpoint lokal saja; daftar file berubah per task ada di laporan worker.

### File berubah per task (untuk rekonstruksi commit final)

- Task 0: `docs/superpowers/plans/2026-12-04-ultiwa-p7-ringkasan-mcp-rilis.md` (baru)
- Task 1: `app/src/ringkasan/mod.rs` (baru), `app/src/http/handlers/ringkasan.rs` (baru), `app/src/lib.rs`, `app/src/http/handlers/mod.rs`, `app/src/routes/web.rs`
- Task 2: `app/database/migrations/0019_01_01_000000_jejak_mcp.rs` (baru), `app/src/models/jejak_mcp.rs` (baru), `app/src/models/mod.rs`
- Task 3: `app/src/mcp/alat/lengkap.rs` (baru), `app/src/mcp/alat/mod.rs`, `app/src/mcp/alat/ringkasan.rs`, `app/src/mcp/mod.rs`
- Task 4: `app/src/mcp/alat/lengkap.rs`, `app/src/http/handlers/mcp.rs`, `app/src/report/mod.rs`, `app/src/http/handlers/report.rs`
- Task 5: `app/tests/mcp_lengkap.rs` (baru), `app/tests/ringkasan.rs` (baru)
- Task 6: `panel/src/routes/_app/index.tsx`, `panel/src/routes/_app/kunci-api.tsx`, `panel/src/routes/_app/pengaturan.tsx`, `panel/src/routes/_app/pengaturan/index.tsx`, `panel/src/config/menu.ts`, `panel/src/lib/ultiwa-api.ts`, `panel/src/routeTree.gen.ts` (regenerasi build), `app/public/*` (hasil build panel); DIHAPUS: `panel/src/routes/_app/pengguna.tsx`, `panel/src/routes/_app/tagihan.tsx`, `panel/src/routes/_app/audit.tsx`, `panel/src/routes/_app/pengaturan/merek.tsx`, `seo.tsx`, `surel.tsx`, `telegram.tsx`, `notifikasi.tsx`, `tampilan.tsx`, `panel/src/features/pengguna/` (folder)
- Task 7: `scripts/build-linux.sh`, `README.md`, `deploy/muse/README.md` (baru), `docs/superpowers/plans/2026-12-04-ultiwa-roadmap.md`, `deploy/vps/compose.yaml` (tidak berubah — gateway service sudah ada sejak P3, diverifikasi koheren statis)
- Task 8: deploy saja (binary, public di `ultiwa-deploy/`; cadangan `ultiwa-deploy/public.bak-r7`) + dokumen rencana ini
