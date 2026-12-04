# ULTIWA Rencana 6 — Grup & Report Harian Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** ULTIWA merekam grup WhatsApp pada nomor unofficial (opt-in per grup lewat sinkronisasi dari gateway), menyimpan pesan grup, membuat report harian terjadwal per grup (AI fungsi `report` + template), mengirim report sebagai **DRAF ke WA pemilik**, dan memposting ke grup **HANYA** setelah pemilik menyetujuinya di panel — semua teruji dengan socket WA palsu dan jalur di-fake (tidak ada nomor asli tertaut).

**Architecture:** Gateway (Node) menambah dua endpoint internal: `GET /nomor/:nomor/grup` (Baileys `groupFetchAllParticipating`) dan `POST /nomor/:nomor/kirim-grup` (kirim teks ke JID grup, dedupe idempotency seperti kirim 1-on-1). Panel (Rust) menambah tabel `grup`, `pesan_grup`, `report_grup`; endpoint internal gateway yang dulu mengakui-dan-buang pesan grup kini menyimpan ke `pesan_grup` HANYA bila grup terdaftar DAN `direkam=true` (dedupe `id_eksternal` per grup). Modul baru `app/src/report/` berisi layanan pembuatan report (template + ringkasan AI fungsi `report` dengan fallback statistik deterministik), fungsi murni penentu jadwal terbit (Asia/Jakarta, WIB = UTC+7), dan **satu-satunya** fungsi pengirim ke grup `kirim_ke_grup` yang hanya dipanggil handler `setujui`. Perintah konsol `report:terbit` dijadwalkan tiap menit (pola `kirim:sinkron`).

**Tech Stack:** Rust ≥1.99 `laravel-rust` 0.2 (scheduler framework + perintah konsol), Node ≥20 ESM (`node:test`, socket palsu), `ai::pemanggil::panggil` (fake via `client::fake`); panel ozorapanel (React 19 + TanStack Router).

**Spec:** [`docs/PRD.md`](../../PRD.md) §4 no.9 (grup: pilih grup yang direkam, pesan tersimpan, report harian terjadwal, report dikirim sebagai DRAF ke WA pemilik lalu diposting setelah disetujui), §6 anti-goal ("Report diposting ke grup tanpa persetujuan pemilik" = GAGAL), §10 (draf dikirim lewat nomor unofficial yang merekam grup itu) · Aturan sync 2026-12-04 20:09 (TANPA push GitHub; checkpoint lokal saja, push DEFERRED ke sync final pasca-Rencana 7 + audit).

## Global Constraints

- Jangan pernah menjalankan atau menulis `sudo`, `su`, atau `doas`.
- **TIDAK ADA push GitHub.** Push DEFERRED ke sync final.
- **DRAFT-FIRST SELALU (anti-goal §6):** tidak ada jalur kode yang mengirim ke grup kecuali handler `POST /api/report/{id}/setujui`. Fungsi `report::kirim_ke_grup` adalah satu-satunya pemanggil `KlienGateway::kirim_grup`, dan hanya dipanggil dari handler `setujui`. Pembuatan report, scheduler, dan notifikasi pemilik TIDAK PERNAH mengirim ke grup.
- Notifikasi draf ke pemilik = pesan 1-on-1 lewat `jalur::kirim_pesan` dari nomor grup itu sendiri ke `pengaturan.nomor_pemilik`; kegagalannya tidak menggagalkan report (status tetap lanjut ke `menunggu`, galat dicatat).
- Tidak ada nomor WA asli tertaut di ULTIWA: semua kirim di test di-fake (`client::fake` untuk gateway/Kirim/AI). Fitur grup live = MENUNGGU PEMILIK (pairing nomor baru).
- Jangan sentuh DANWA dan grup-grupnya; otomasi grup DANWA tetap di DANWA (PRD §5).
- Layanan hanya lewat `ultiwa-ctl.sh`/`start-ultiwa.sh`; verifikasi DANWA publik 200 di penutup.
- Rahasia tidak pernah masuk log/repo; gateway tetap 127.0.0.1 + token bersama.

## Keputusan yang dicatat

1. **Rekaman opt-in:** sinkronisasi grup (`POST /api/grup/sinkron`) meng-upsert baris `grup` dari daftar gateway; `direkam` bawaan `false` dan upsert TIDAK PERNAH menimpa `direkam`/`jam_terbit`/`template_report`/`gaya_bahasa`/`usaha_id` yang sudah diatur pemilik — hanya `nama` yang disegarkan.
2. **Penyimpanan pesan grup:** di endpoint internal yang sama (`POST /internal/gateway/pesan`). Cari `grup` by (nomor_id, jid); ketemu + `direkam=true` + `aktif` → simpan `pesan_grup` (dedupe: `id_eksternal` unik per grup, cek dulu sebelum insert); selain itu akui `disimpan:false` (perilaku lama tidak berubah). Nama grup dari payload dipakai menyegarkan `grup.nama` bila kosong/berubah.
3. **Periode report:** jendela 24 jam berakhir pada saat pembuatan (`periode_selesai = sekarang`, `periode_mulai = selesai − 24 jam`). Placeholder template: `{{nama_grup}}`, `{{tanggal}}` (tanggal WIB periode_selesai, format `YYYY-MM-DD`), `{{jumlah_pesan}}`, `{{jumlah_pengirim}}`, `{{ringkasan}}`.
4. **Ringkasan AI:** fungsi AI `report`; prompt sistem = gaya bahasa grup, else gaya bahasa usaha grup, else bawaan netral. Bila fungsi `report` belum diatur/provider gagal → ringkasan fallback deterministik: total pesan, jumlah pengirim, dan 3 pengirim teraktif dengan hitungannya; report tetap dibuat, fallback dicatat di log (`tracing`) — bukan kegagalan.
5. **Template bawaan** (bila `template_report` kosong):
   ```
   Report Harian {{nama_grup}} — {{tanggal}}

   {{ringkasan}}

   Total pesan: {{jumlah_pesan}} dari {{jumlah_pengirim}} pengirim.
   ```
6. **Alur status report:** buat → `draf` → (notifikasi pemilik dicoba) → `menunggu` → `setujui` → kirim ke grup → `terkirim` (+`dikirim_pada`) atau `gagal` (+`galat`, boleh `setujui` lagi untuk mencoba ulang) ; `tolak` dari `draf`/`menunggu`/`gagal` → `ditolak` (terminal, tidak pernah terkirim). `disetujui_pada` diisi saat setujui berhasil masuk antrean kirim (sebelum kirim dicoba).
7. **Buat-ulang:** `POST /api/report/{id}/buat-ulang` hanya dari `draf`/`menunggu`: regenerasi isi dari jendela 24 jam terakhir, status kembali ke alur draf→menunggu, notifikasi pemilik dicoba lagi. Murah karena memakai layanan `report::buat` yang sama — DIMASUKKAN.
8. **Scheduler:** perintah `report:terbit` tiap menit. Fungsi murni `report::jadwal::harus_terbit(jam_terbit, sekarang_epoch, sudah_ada_hari_ini) -> bool`: konversi epoch → waktu WIB (UTC+7 tetap, tanpa dependensi tz baru), cocok bila `HH:MM` WIB == `jam_terbit` dan belum ada report untuk tanggal WIB itu. Unit-test terpisah dari jam sistem.
9. **Kirim ke grup di gateway:** JID grup dipakai apa adanya (berakhiran `@g.us`, TIDAK ditambah suffix seperti kirim 1-on-1). Dedupe memakai peta yang sama dengan kunci berawalan `grup|` supaya tidak bentrok dengan kunci 1-on-1. Idempotency key dari panel: `report-<report_id>` (retry setujui sesudah `gagal` memakai key yang sama → gateway men-dedupe bila kirim pertama sebenarnya sampai).
10. **Panel:** halaman Grup dan Report mengikuti pola halaman Latihan (Kartu, minta(), toast sonner, Konfirmasi AlertDialog untuk setujui). Toggle `direkam` memakai `Sakelar`.

---

### Task 1: Gateway — daftar grup + kirim grup

**Files:**
- Modify: `gateway/lib/manager.js` (`daftarGrup`, `kirimGrup`)
- Modify: `gateway/lib/baileys.js` (wrapper socket: `groupFetchAllParticipating`)
- Modify: `gateway/lib/http.js` (`GET /nomor/:nomor/grup`, `POST /nomor/:nomor/kirim-grup`)
- Modify: `gateway/test/manager.test.js`, `gateway/test/http.test.js` (socket palsu: `groupFetchAllParticipating`)

**Interfaces:**
- `manager.daftarGrup(nomor)` → `[{jid, nama, peserta}]` dari `socket.groupFetchAllParticipating()` (objek JID → metadata `{subject, participants[]}`); nomor tak terhubung → `GalatGateway('tidak-terhubung')`; socket tanpa fungsi itu → `GalatGateway('tidak-didukung')`.
- `manager.kirimGrup(nomor, jid, isi, idempotencyKey)` → `{id}`; dedupe per (nomor, `grup|jid|key`); JID dipakai apa adanya.
- HTTP: `GET /nomor/:nomor/grup` → 200 `data: [{jid, nama, peserta}]`; `POST /nomor/:nomor/kirim-grup {jid, isi, idempotency_key}` → 200 `data: {id}`; validasi jid/isi kosong → 422; semua di balik token.

- [x] **Step 1: Test socket palsu** — daftar grup (2 grup, hitungan peserta), kirim grup terkirim ke JID apa adanya, dedupe key sama hanya mengirim sekali, nomor tak terhubung ditolak; HTTP: tanpa token 401, daftar grup + kirim grup lewat HTTP.
- [x] **Step 2: Implementasi manager + baileys + http** sampai `npm test` gateway hijau.

### Task 2: Skema + model (grup, pesan_grup, report_grup) + klien gateway Rust

**Files:**
- Create: `app/database/migrations/0018_01_01_000000_grup_report.rs`
- Create: `app/src/models/grup.rs`, `app/src/models/pesan_grup.rs`, `app/src/models/report_grup.rs`
- Modify: `app/src/models/mod.rs`
- Modify: `app/src/gateway/mod.rs` (`daftar_grup`, `kirim_grup`, struct `GrupGateway`)

**Interfaces:**
- `grup`: id, nomor_id FK cascade, usaha_id nullable FK null_on_delete, jid, nama, direkam bool default false, jam_terbit nullable string, template_report nullable text, gaya_bahasa nullable, aktif bool default true, dibuat_pada, timestamps; unik (nomor_id, jid).
- `pesan_grup`: id, grup_id FK cascade, pengirim, nama_pengirim nullable, isi nullable text, id_eksternal nullable, waktu, timestamps; unik (grup_id, id_eksternal).
- `report_grup`: id, grup_id FK cascade, periode_mulai, periode_selesai, isi text, status default `draf` (`draf|menunggu|disetujui|ditolak|terkirim|gagal`), dibuat_pada, disetujui_pada nullable, dikirim_pada nullable, galat nullable text, timestamps.
- `KlienGateway::daftar_grup(nomor) -> Result<Vec<GrupGateway>, GalatGateway>`; `KlienGateway::kirim_grup(nomor, jid, isi, idempotensi) -> Result<String, GalatGateway>`.

- [x] **Step 1: Tulis migrasi + model** mengikuti pola migrasi/model Rencana 5.
- [x] **Step 2: Tambah metode klien gateway** mengikuti pola `kirim`.
- [x] **Step 3: `cargo test` hijau** (migrasi jalan di refresh_database test).

### Task 3: Penyimpanan pesan grup masuk + API Grup

**Files:**
- Modify: `app/src/http/handlers/gateway_internal.rs` (cabang grup menyimpan bila direkam)
- Create: `app/src/http/handlers/grup.rs`
- Modify: `app/src/http/handlers/mod.rs`, `app/src/routes/web.rs`

**Interfaces:**
- Cabang grup endpoint internal: cari grup (nomor_id, jid); simpan bila ada + `direkam` + `aktif`, dedupe `id_eksternal`; balasan tetap `{diterima, disimpan}`.
- `POST /api/grup/sinkron {nomor_id}` → panel memanggil `KlienGateway::daftar_grup` untuk nomor itu (harus unofficial), upsert per Keputusan 1; balasan `{disinkronkan: n}`.
- `GET /api/grup` → daftar + nomor, usaha, `jumlah_pesan` tersimpan.
- `PATCH /api/grup/{id}` → usaha_id (nullable), direkam, jam_terbit (nullable, format `HH:MM` divalidasi), template_report (nullable), gaya_bahasa (nullable), aktif.
- `GET /api/grup/{id}/pesan` → pesan tersimpan terbaru, paginasi standar.
- Semua butuh sesi (401 tanpa login).

- [x] **Step 1: Implementasi cabang grup + handler grup + rute.**

### Task 4: Layanan report + scheduler

**Files:**
- Create: `app/src/report/mod.rs` (layanan `buat`, template, fallback, `kirim_ke_grup`, `jadwal::harus_terbit`)
- Create: `app/src/console/report_terbit.rs` (perintah `report:terbit`)
- Modify: `app/src/lib.rs` (`pub mod report;`), `app/src/console/mod.rs` (daftarkan perintah + jadwal tiap menit)

**Interfaces:**
- `report::buat(grup_id) -> Result<ReportGrup, String>` — kumpulkan pesan 24 jam, ringkasan AI/fallback, isi template, simpan status `draf`, coba notifikasi pemilik (galat → catat `galat`, tidak menggagalkan), status → `menunggu`.
- `report::kirim_ke_grup(report: &ReportGrup) -> Result<String, GalatKirimPesan>` — SATU-SATUNYA pintu kirim ke grup; hanya dipanggil handler setujui (Task 5).
- `report::jadwal::harus_terbit(jam_terbit: &str, sekarang_epoch: i64, sudah_ada_hari_ini: bool) -> bool` — murni, unit-test (cocok, tidak cocok, sudah ada, jam_terbit tak valid).
- `report::jadwal::tanggal_wib(epoch) -> String` + `jam_menit_wib(epoch) -> String` — konversi UTC+7 murni, unit-test.
- Perintah `report:terbit`: untuk tiap grup `direkam=true` + `jam_terbit` terisi + `aktif`, pakai `harus_terbit` (sudah-ada dicek dari report_grup bertanggal WIB sama) → `report::buat`.

- [x] **Step 1: Unit test fungsi jadwal + pengisi template.**
- [x] **Step 2: Implementasi layanan + perintah + jadwal** sampai test Task 6 hijau.

### Task 5: API Report + gerbang persetujuan

**Files:**
- Create: `app/src/http/handlers/report.rs`
- Modify: `app/src/http/handlers/mod.rs`, `app/src/routes/web.rs`

**Interfaces:**
- `GET /api/report?status&grup_id` → daftar terbungkus envelope (+ nama grup/nomor).
- `GET /api/report/{id}` → detail penuh (isi, periode, status, galat, penanda waktu).
- `POST /api/report/{id}/setujui` → hanya dari `menunggu`/`gagal`: isi `disetujui_pada`, panggil `report::kirim_ke_grup` (idempotency `report-<id>`); sukses → `terkirim` + `dikirim_pada`; gagal → `gagal` + `galat`. Dari status lain → 422.
- `POST /api/report/{id}/tolak` → dari `draf`/`menunggu`/`gagal` → `ditolak`; dari status final → 422. Tidak pernah mengirim.
- `POST /api/report/{id}/buat-ulang` → dari `draf`/`menunggu`: regenerasi lewat `report::buat`-untuk-report-ini (isi + periode diperbarui, status kembali `menunggu` sesudah notifikasi dicoba).
- `POST /api/report/buat {grup_id}` → buat report manual sekarang (untuk panel & test; tetap draf-first).
- Semua butuh sesi (401 tanpa login).

- [x] **Step 1: Implementasi handler + rute.**

### Task 6: Test integrasi Rust (grup + report)

**Files:**
- Create: `app/tests/grup.rs`, `app/tests/report.rs`
- Modify: `app/tests/gateway.rs` (kasus grup lama disesuaikan: tetap `disimpan:false` tanpa baris grup)

**Cakupan:**
- Pesan grup masuk: tersimpan hanya bila grup ada + `direkam=true`; tidak tersimpan bila `direkam=false` / grup tak ada; duplikat `id_eksternal` tidak menggandakan; pesan grup TIDAK membuat percakapan/pesan 1-on-1.
- Sinkron: fake gateway mengembalikan 2 grup → 2 baris ter-upsert; sinkron ulang tidak mereset `direkam`/`jam_terbit` yang sudah diatur; nomor official → 422; tanpa login → 401.
- Pembuatan report: AI `report` di-fake → template terisi (nama grup, tanggal, jumlah, ringkasan AI); tanpa template → template bawaan; fungsi `report` belum diatur → fallback statistik (pengirim teraktif + hitungan) dan report tetap `menunggu`.
- Notifikasi pemilik: jalur di-fake → satu kirim 1-on-1 ke nomor pemilik dari nomor grup, berawalan DRAF; fake jalur gagal (500) → report tetap `menunggu` dengan `galat` tercatat.
- **GERBANG PERSETUJUAN:** report `menunggu` → assert TIDAK ADA panggilan kirim-grup ke gateway (fake `assert_not_sent` untuk path `kirim-grup`); `setujui` → tepat satu kirim-grup berisi teks report, status `terkirim`; `tolak` → tidak ada kirim-grup selamanya + status `ditolak`; kirim-grup gagal saat setujui → status `gagal`, setujui ulang berhasil → `terkirim`; setujui dari `ditolak`/`terkirim` → 422.
- API grup/report tanpa sesi → 401.

- [x] **Step 1: Tulis test, jalankan, implementasi sampai hijau.**

### Task 7: Panel — halaman Grup & Report

**Files:**
- Create: `panel/src/routes/_app/grup.tsx`, `panel/src/routes/_app/report.tsx`
- Modify: `panel/src/config/menu.ts` (entri "Grup" + "Report", grup ULTIWA), `panel/src/lib/ultiwa-api.ts` (tipe `Grup`, `PesanGrup`, `ReportGrup`), route tree (regenerasi TanStack saat build)

**Isi halaman Grup:**
- Pemilih nomor unofficial + tombol "Sinkron Grup"; daftar grup: nama, JID, nomor, usaha (pemilih tempel usaha), Sakelar direkam, jumlah pesan tersimpan, jam_terbit (input `HH:MM`), editor template_report (textarea + daftar placeholder), gaya bahasa; penampil pesan tersimpan per grup. Bahasa Indonesia.

**Isi halaman Report:**
- Daftar report: lencana status (draf/menunggu/disetujui/ditolak/terkirim/gagal), grup, periode, waktu buat; tombol "Buat Report" per grup aktif (dari daftar grup); detail: isi report utuh, galat bila ada; tombol **Setujui & Posting** dengan dialog Konfirmasi (posting berdampak nyata), **Tolak**, **Buat Ulang** (saat draf/menunggu). Status draf/menunggu ditandai jelas sebagai BELUM terposting.

- [x] **Step 1: Implementasi halaman + menu + tipe.**
- [x] **Step 2: `pnpm build` + `pnpm test` hijau.**

### Task 8: Deploy + verifikasi live

- [x] **Step 1: Suite penuh hijau**: cargo, panel, gateway.
- [x] **Step 2: Build musl** (`scripts/build-linux.sh`), salin binary + public + gateway ke deploy, `./bin/ultiwa migrate`, `ultiwa-ctl.sh restart` (semua layanan termasuk gateway — kode gateway berubah).
- [x] **Step 3: Verifikasi live**: `/up` 200; API baru tanpa sesi → 401 (`/api/grup`, `/api/report`); halaman SPA `/grup` + `/report` 200; gateway `/sehat` 200; DANWA publik 200.
- [x] **Step 4: Catatan lokal** (daftar file berubah per task untuk rekonstruksi commit final; push DEFERRED).

## Review Focus

1. Anti-goal §6: tidak ada kirim ke grup di luar `setujui` — audit: `kirim_grup` (klien gateway) hanya dirujuk `report::kirim_ke_grup`, dan itu hanya dipanggil handler setujui. Task 4, 5, 6.
2. Pesan grup hanya tersimpan bila opt-in (`direkam`); sinkron tidak pernah mereset pengaturan pemilik. Task 3, 6.
3. Kegagalan AI dan kegagalan notifikasi pemilik tidak pernah menggagalkan report dan tidak pernah memposting apa pun. Task 4, 6.
4. Fungsi jadwal murni dan teruji terpisah dari jam sistem; tanggal memakai WIB. Task 4, 6.
5. Fitur grup live (nomor tertaut, grup asli, report asli) = MENUNGGU PEMILIK — tidak menghalangi penutupan rencana.

## Catatan Eksekusi (2026-12-04, worker Plan 6)

- **Test:** gateway 15/15 (node:test; +3 dari 12), cargo 134/134 (117 baseline + 14 integrasi baru di tests/grup.rs 6 + tests/report.rs 8 + 3 unit di report::tests), panel vitest 94/94 + `vite build` + `tsc --noEmit` bersih.
- **Deploy:** build musl OK; services distop via ultiwa-ctl, binary+public diganti (cadangan public lama: `ultiwa-deploy/public.bak-r6`), `./bin/ultiwa migrate` menjalankan `0018_01_01_000000_grup_report`, `ultiwa-ctl.sh restart` semua layanan (start-ultiwa.sh menyalin file gateway baru dari source). Verifikasi live: publik `/up` 200, gateway `/sehat` 200, `/api/grup` + `/api/report` tanpa sesi → 401, SPA `/grup` + `/report` 200, DANWA publik 200. Perintah `report:terbit` terdaftar di binary terpasang (`ultiwa list`).
- **Audit anti-goal:** `grep kirim_grup` di app/src — `KlienGateway::kirim_grup` hanya dipanggil `report::kirim_ke_grup`, dan itu hanya dipanggil handler `setujui` (handlers/report.rs:131). Tidak ada jalur kirim grup lain.
- **Adaptasi:** (1) `PATCH /api/grup` menambah field `lepas_usaha: bool` untuk melepas tempelan usaha (JSON null tak bisa dibedakan dari absen di input framework). (2) Idempotency posting grup = `report-<id>` tetap sama pada retry setujui — gateway men-dedupe bila kirim pertama sebenarnya sampai. (3) `disetujui_pada` diisi saat setujui pertama kali diproses (sebelum kirim dicoba), sesuai Keputusan 6. (4) Status ctl untuk web/gateway menampilkan "sedang restart" pada pidfile anak — pola yang sama terlihat SEBELUM deploy; kedua layanan terbukti melayani (200) dan log bersih, bukan regresi Plan 6.
- **MENUNGGU PEMILIK:** pairing nomor unofficial baru untuk ULTIWA (belum ada nomor tertaut → sinkron grup, rekaman, dan report live belum bisa diuji dengan grup asli); fungsi AI `report` belum diatur provider/model aslinya (fallback statistik aktif sampai diatur); nomor pemilik di Pengaturan harus terisi agar draf report terkirim ke WA pemilik.
- **Push GitHub: DEFERRED** (aturan sync 2026-12-04 20:09) — checkpoint lokal saja.

### File berubah per task (untuk rekonstruksi commit final)

- Task 1: `gateway/lib/manager.js`, `gateway/lib/baileys.js`, `gateway/lib/http.js`, `gateway/test/manager.test.js`, `gateway/test/http.test.js`
- Task 2: `app/database/migrations/0018_01_01_000000_grup_report.rs` (baru), `app/src/models/grup.rs` (baru), `app/src/models/pesan_grup.rs` (baru), `app/src/models/report_grup.rs` (baru), `app/src/models/mod.rs`, `app/src/gateway/mod.rs`
- Task 3: `app/src/http/handlers/gateway_internal.rs`, `app/src/http/handlers/grup.rs` (baru), `app/src/http/handlers/mod.rs`, `app/src/routes/web.rs`
- Task 4: `app/src/report/mod.rs` (baru), `app/src/console/report_terbit.rs` (baru), `app/src/console/mod.rs`, `app/src/lib.rs`
- Task 5: `app/src/http/handlers/report.rs` (baru), `app/src/http/handlers/mod.rs`, `app/src/routes/web.rs`
- Task 6: `app/tests/grup.rs` (baru), `app/tests/report.rs` (baru) — tests/gateway.rs tidak perlu diubah (kasus grup lama tetap lolos)
- Task 7: `panel/src/routes/_app/grup.tsx` (baru), `panel/src/routes/_app/report.tsx` (baru), `panel/src/config/menu.ts`, `panel/src/lib/ultiwa-api.ts`, `panel/src/routeTree.gen.ts` (regenerasi build), `app/public/*` (hasil build panel)
- Task 8: deploy saja (binary, public, gateway files di `ultiwa-deploy/`) + dokumen rencana ini
